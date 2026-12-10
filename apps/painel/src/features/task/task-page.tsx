import { useEffect, useMemo, useState } from 'react';
import { listOf, useResource, type SpecDetail, type TaskDetail, type TaskSummary } from '../../shared/api';
import { buildReferences, type ReferenceIndex } from '../../shared/references';
import { useReferencePopover } from '../../shared/ref-popover';
import { Markdown, slug } from '../../shared/markdown';
import { navigate, onLinkClick } from '../../shared/router';
import { LoopsPanel } from '../../shared/loops-panel';
import { ItemHeader } from '../../shared/item-page/item-header';
import { ItemStateBand } from '../../shared/item-page/item-state-band';
import { ItemTabs, useItemTabs } from '../../shared/item-page/item-tabs';
import { TaskDetails, TaskFacts } from './task-sections';
import { ItemCard, ItemCardSection } from '../../shared/item-page/item-card';
import card from '../../shared/item-page/item-page.module.css';
import { statusLabel } from '../../shared/status';
import { ChevronLeftIcon, ChevronRightIcon } from '../../ui/icons';
import { taskState } from './task-state';
import { Callout } from '../../ui/callout/callout';
import { Button } from '../../ui/button/button';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import page from '../../shared/page.module.css';
import { EvidenceList } from './evidence-list/evidence-list';
import { DiffReview } from './diff-review/diff-review';
import { TaskDiff } from './task-diff/task-diff';
import styles from './task-page.module.css';

/** Ordem de leitura: primeiro o que interessa a quem decide, depois o que é roteiro do agente. */
const HUMAN = [
  { file: 'executivo', title: 'Resumo executivo' },
  { file: 'tecnico', title: 'Detalhes técnicos' },
  { file: 'criterios', title: 'Critérios de conclusão' },
];
const AGENT = [
  { file: 'execucao', title: 'Execução' },
  { file: 'verificacao', title: 'Verificação' },
  { file: 'registro', title: 'Registro de execução' },
];

const ANCHORS = { documento: 'resumo', detalhes: 'dados', arquivos: 'dados' };
const NO_REVIEW_MESSAGE = 'Nenhuma outra tarefa da onda tem evidência a conferir.';
const KEY_BLOCKERS = 'input, textarea, select, [contenteditable="true"], [role="tablist"], dialog';

function taskNumber(id: string): number {
  return Number(id.replace(/\D/g, ''));
}

function waveTasks(tasks: TaskSummary[], id: string, wave: string): TaskSummary[] {
  const current = tasks.find((item) => item.id === id);
  if (!wave) return current ? [current] : [];
  const same = tasks.filter((item) => item.wave === wave);
  const list = current && !same.includes(current) ? [...same, current] : same;
  return list.sort((a, b) => taskNumber(a.id) - taskNumber(b.id));
}

async function hasReviewToCheck(spec: string, id: string): Promise<boolean> {
  try {
    const response = await fetch(`/api/tarefas/${encodeURIComponent(spec)}/${encodeURIComponent(id)}`);
    if (!response.ok) return false;
    const detail = (await response.json()) as TaskDetail;
    return (detail.reviews ?? []).some((review) => review.status === 'a conferir');
  } catch {
    return false;
  }
}

function WaveBar({ spec, task, wave, tasks, onReview }: { spec: string; task: string; wave: string; tasks: TaskSummary[]; onReview: () => void }) {
  const list = waveTasks(tasks, task, wave);
  const index = list.findIndex((item) => item.id === task);
  const previous = index > 0 ? list[index - 1] : undefined;
  const next = index >= 0 && index < list.length - 1 ? list[index + 1] : undefined;
  const [searching, setSearching] = useState(false);
  const [message, setMessage] = useState('');
  useEffect(() => setMessage(''), [task]);
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
      if ((event.target as Element | null)?.closest?.(KEY_BLOCKERS)) return;
      const target = event.key === 'ArrowLeft' ? previous : event.key === 'ArrowRight' ? next : undefined;
      if (target) navigate(`/tarefas/${spec}/${target.id}`);
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [previous, next, spec]);

  async function nextToReview() {
    setSearching(true);
    setMessage('');
    const candidates = [...list.slice(index + 1), ...list.slice(0, index)];
    for (const candidate of candidates) {
      if (await hasReviewToCheck(spec, candidate.id)) {
        onReview();
        navigate(`/tarefas/${spec}/${candidate.id}#evidencias`);
        setSearching(false);
        return;
      }
    }
    setMessage(NO_REVIEW_MESSAGE);
    setSearching(false);
  }

  return (
    <nav aria-label="Tarefas da onda" className={styles.waveBar}>
      {previous && <a href={`/tarefas/${spec}/${previous.id}`} onClick={onLinkClick} aria-label={`Tarefa anterior: ${previous.id}`} className={styles.waveStep}><ChevronLeftIcon size={16} /></a>}
      <span className={styles.wavePosition}>{wave ? `${task} · Onda ${wave} · ${index + 1} de ${list.length}` : `${task} · Sem onda`}</span>
      {next && <a href={`/tarefas/${spec}/${next.id}`} onClick={onLinkClick} aria-label={`Próxima tarefa: ${next.id}`} className={styles.waveStep}><ChevronRightIcon size={16} /></a>}
      {list.length > 1 && <Button variant="ghost" className={styles.waveAction} loading={searching} onClick={nextToReview}>Próxima a conferir</Button>}
      {list.length > 1 && <p role="status" className={styles.waveMessage}>{message}</p>}
    </nav>
  );
}

export function TaskPage({ spec, task, version }: { spec: string; task: string; version: number }) {
  const detail = useResource<TaskDetail>(`/api/tarefas/${encodeURIComponent(spec)}/${encodeURIComponent(task)}`, version);
  const specDetail = useResource<SpecDetail>(`/api/specs/${encodeURIComponent(spec)}`, version);
  const references = useMemo(() => (specDetail.kind === 'ready' ? buildReferences(specDetail.data.markdown, specDetail.data.tasks, spec) : new Map()), [specDetail, spec]);
  const { bind, popover } = useReferencePopover(references);
  const tabs = useItemTabs(ANCHORS);

  if (detail.kind === 'loading') return <LoadingState label={`Carregando ${task}`} rows={8} />;
  if (detail.kind === 'error') return <ErrorState title={`Não foi possível abrir ${task}`} description={detail.message} retryLabel="Tentar de novo" onRetry={detail.retry} />;

  const { state, files } = detail.data;
  const loops = detail.data.loops ?? [];
  const specReady = specDetail.kind === 'ready' ? specDetail.data : null;
  const waitingOn = listOf(state.waiting_on ?? '');
  const results: [string, string][] = [
    ['Testes', state.tests_result],
    ['Regressão', state.regression_result],
    ['Evidências', state.evidence_result],
  ];
  const aval = taskState(detail.data, specReady);
  const diffReviews = detail.data.diff_reviews ?? [];
  const agent = (
    <>
      <p className={styles.tabIntro}>Roteiro que o agente segue: arquivos, passos, comandos de verificação e o registro de cada etapa.</p>
      <ItemCard><TaskParts parts={AGENT} files={files} empty="Vazio." references={references} bind={bind} /></ItemCard>
    </>
  );
  const conducted = specReady?.autonomy && !specReady.autonomy.revogado ? specReady.autonomy : null;
  const conduction = (
    <ItemCard>
      <ItemCardSection title="Condução e aval" hint={conducted ? `aval da spec até ${statusLabel(conducted.ate)}` : 'sem aval'}>
        <p className={card.muted}>{conducted ? `Tarefa conduzida pelo aval da ${spec}, até ${statusLabel(conducted.ate)}.` : 'Sem aval: o agente espera você a cada portão.'}</p>
        {loops.length === 0 ? <p className={card.muted}>Nenhuma volta registrada.</p> : null}
      </ItemCardSection>
      <LoopsPanel loops={loops} spec={spec} linkTasks={false} />
    </ItemCard>
  );
  return (
    <div className={page.stack}>
      <ItemHeader level="task" id={`${spec} · ${state.id}`} status={state.status} title={state.title} lead={state.description?.replace(/`/g, '')} />
      {state.status === 'blocked' ? <Callout tone="warning" title="Bloqueada">{state.waiting_reason || 'A tarefa está bloqueada.'}</Callout> : null}
      {state.status !== 'blocked' && waitingOn.length > 0 ? (
        <Callout tone="info" title="Em espera">{`Espera ${waitingOn.join(', ')}${state.waiting_reason ? `: ${state.waiting_reason}` : ''}`}</Callout>
      ) : null}
      <ItemStateBand state={aval} onReveal={tabs.select} />
      {specReady && <WaveBar spec={spec} task={state.id} wave={state.wave ?? ''} tasks={specReady.tasks} onReview={() => tabs.select('evidencias')} />}
      <ItemTabs
        state={tabs}
        label="Abas da tarefa"
        tabs={[
          { id: 'resumo', label: 'Resumo', panel: <ItemCard><TaskParts parts={HUMAN} files={files} empty="Ainda não escrito." references={references} bind={bind} /></ItemCard> },
          { id: 'evidencias', label: 'Evidências', panel: <EvidenceList detail={detail.data} headingId="evidencias-lista" /> },
          { id: 'mudancas', label: 'Mudanças', panel: <><DiffReview reviews={diffReviews} /><TaskDiff spec={spec} task={state.id} status={state.status} version={version} /></> },
          { id: 'agente', label: 'Para o agente', panel: agent },
          { id: 'aval', label: 'Condução e aval', panel: conduction },
          { id: 'dados', label: 'Dados', panel: <ItemCard><TaskFacts state={state} spec={spec} specTasks={specReady?.tasks ?? null} bind={bind} /><TaskDetails state={state} results={results} /></ItemCard> },
        ]}
      />
      {popover}
    </div>
  );
}

function TaskParts({ parts, files, empty, references, bind }: { parts: { file: string; title: string }[]; files: Record<string, string>; empty: string; references: ReferenceIndex; bind: (element: HTMLElement | null) => void }) {
  return (
    <>
      {parts.map((part) => (
        <ItemCardSection key={part.file} title={part.title} headingId={slug(part.title)}>
          {files[part.file] ? <Markdown source={stripTitle(files[part.file])} prefix={`${part.file}-`} references={references} bind={bind} /> : <p className={card.muted}>{empty}</p>}
        </ItemCardSection>
      ))}
    </>
  );
}

function stripTitle(markdown: string): string {
  return markdown.replace(/^##+ .*\n/, '').replace(/^### /gm, '#### ');
}
