import { useEffect, useMemo, useState } from 'react';
import { useResource, type SpecDetail, type TaskDetail, type TaskSummary } from '../../shared/api';
import { buildReferences, type ReferenceIndex } from '../../shared/references';
import { useReferencePopover } from '../../shared/ref-popover';
import { Markdown, slug } from '../../shared/markdown';
import { navigate, onLinkClick } from '../../shared/router';
import { LoopsPanel } from '../../shared/loops-panel';
import { ItemHeader } from '../../shared/item-page/item-header';
import { ItemNotices } from '../../shared/item-page/item-notices';
import { ItemStateBand } from '../../shared/item-page/item-state-band';
import { PromotedLine, SpecLine } from '../../shared/item-page/spec-line';
import { taskLevel } from '../../shared/work-item/level-chip';
import { countOf, ItemTabs, useItemTabs } from '../../shared/item-page/item-tabs';
import { TaskDetails, TaskFacts } from './task-sections';
import { CardTabs } from '../../shared/item-page/card-tabs';
import { ItemCard, ItemCardSection } from '../../shared/item-page/item-card';
import card from '../../shared/item-page/item-page.module.css';
import { statusLabel } from '../../shared/status';
import { ChevronLeftIcon, ChevronRightIcon } from '../../ui/icons';
import { taskNotices, taskState } from './task-state';
import { Button } from '../../ui/button/button';
import { CopyButton } from '../../ui/copy-button/copy-button';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import page from '../../shared/page.module.css';
import { awaitsDecision } from './evidence-list/evidence-items';
import { EvidenceList } from './evidence-list/evidence-list';
import { DiffReview } from './diff-review/diff-review';
import { SubtaskSection } from './subtasks/subtask-section';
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

const ANCHORS = { documento: 'resumo', detalhes: 'dados', arquivos: 'dados', aval: 'conducao' };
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
    return (detail.reviews ?? []).some((review) => awaitsDecision(review.status));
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

/** Sem `spec`, a página é da tarefa avulsa: a spec não é pedida e o que depende dela fica de fora. */
export function TaskPage({ spec, task, version }: { spec: string | null; task: string; version: number }) {
  const owner = spec ?? task;
  const address = spec === null ? encodeURIComponent(task) : `${encodeURIComponent(spec)}/${encodeURIComponent(task)}`;
  const detail = useResource<TaskDetail>(`/api/tarefas/${address}`, version);
  const specDetail = useResource<SpecDetail>(spec === null ? null : `/api/specs/${encodeURIComponent(spec)}`, version);
  const specReady = spec !== null && specDetail.kind === 'ready' ? specDetail.data : null;
  const references = useMemo(() => (specReady ? buildReferences(specReady.markdown, specReady.tasks, owner) : new Map()), [specReady, owner]);
  const { bind, popover } = useReferencePopover(references);
  const tabs = useItemTabs('task', ANCHORS);

  if (detail.kind === 'loading') return <LoadingState label={`Carregando ${task}`} rows={8} />;
  if (detail.kind === 'error') return <ErrorState title={`Não foi possível abrir ${task}`} description={detail.message} retryLabel="Tentar de novo" onRetry={detail.retry} />;

  const { state, files } = detail.data;
  const loops = detail.data.loops ?? [];
  const results: [string, string][] = [
    ['Testes', state.tests_result],
    ['Regressão', state.regression_result],
    ['Evidências', state.evidence_result],
  ];
  const aval = taskState(detail.data, specReady);
  const diffReviews = detail.data.diff_reviews ?? [];
  const { subtasks } = detail.data;
  const humanParts = (parts: typeof HUMAN) => <TaskParts parts={parts} files={files} empty="Ainda não escrito." references={references} bind={bind} />;
  const agent = (
    <>
      <p className={styles.tabIntro}>Roteiro que o agente segue: arquivos, passos, comandos de verificação e o registro de cada etapa.</p>
      <ItemCard>
        <ItemCardSection title="Para o agente" hint={`${AGENT.length} partes`}>
          <CardTabs
            label="Partes do roteiro"
            tabs={AGENT.map((part) => ({
              id: part.file,
              label: part.title,
              panel: files[part.file] ? <Markdown source={stripTitle(files[part.file])} prefix={`${part.file}-`} references={references} bind={bind} /> : <p className={card.muted}>Vazio.</p>,
            }))}
          />
        </ItemCardSection>
      </ItemCard>
    </>
  );
  const reviewList = detail.data.reviews ?? [];
  const criteria = (files.criterios ?? '').match(/^\s*- \[[ xX]\]/gm)?.length ?? 0;
  const awaitsReview = state.status === 'awaiting_review' && reviewList.some((review) => awaitsDecision(review.status));
  const conducted = specReady?.autonomy && !specReady.autonomy.revogado ? specReady.autonomy : null;
  const conduction = (
    <ItemCard>
      <ItemCardSection title="Condução e aval" hint={conducted ? `aval da spec até ${statusLabel(conducted.ate)}` : 'sem aval'}>
        <p className={card.muted}>{conducted ? `Tarefa conduzida pelo aval da ${spec}, até ${statusLabel(conducted.ate)}.` : 'Sem aval: o agente pede confirmação a cada portão.'}</p>
        {loops.length === 0 ? <p className={card.muted}>Nenhuma volta registrada.</p> : null}
      </ItemCardSection>
      <LoopsPanel loops={loops} spec={owner} linkTasks={false} />
    </ItemCard>
  );
  return (
    <div className={page.stack}>
      <ItemHeader level={taskLevel(state.type ?? '')} id={state.id} status={state.status} title={state.title} lead={state.description?.replace(/`/g, '')} archived={detail.data.archived}>
        {spec === null ? <PromotedLine spec={state.promoted_to} /> : <SpecLine spec={spec} title={specReady?.meta.title} />}
      </ItemHeader>
      <ItemNotices notices={taskNotices(state)} />
      <ItemStateBand state={aval} onReveal={tabs.select} />
      {specReady && <WaveBar spec={owner} task={state.id} wave={state.wave ?? ''} tasks={specReady.tasks} onReview={() => tabs.select('evidencias')} />}
      <ItemTabs
        state={tabs}
        level="task"
        facts={{ awaitsReview }}
        label="Abas da tarefa"
        tabs={[
          { id: 'resumo', label: 'Resumo', count: countOf(criteria), panel: <ItemCard>{humanParts(HUMAN.slice(0, 1))}{subtasks ? <SubtaskSection subtasks={subtasks} /> : null}{humanParts(HUMAN.slice(1))}</ItemCard> },
          files.entrega?.trim() ? { id: 'entrega', label: 'Entrega', panel: <DeliveryText text={files.entrega} references={references} bind={bind} /> } : null,
          { id: 'evidencias', label: 'Evidências', count: countOf(reviewList.length), panel: <EvidenceList detail={detail.data} headingId="evidencias-lista" /> },
          { id: 'mudancas', label: 'Mudanças', panel: <><DiffReview reviews={diffReviews} /><TaskDiff spec={owner} task={state.id} status={state.status} version={version} /></> },
          { id: 'agente', label: 'Para o agente', panel: agent },
          { id: 'conducao', label: 'Condução e aval', panel: conduction },
          { id: 'dados', label: 'Dados', panel: <ItemCard><TaskFacts state={state} spec={owner} specTasks={specReady?.tasks ?? null} bind={bind} /><TaskDetails state={state} results={results} /></ItemCard> },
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

/** O botão copia o texto como está no arquivo; só na tela os títulos descem um nível. */
function DeliveryText({ text, references, bind }: { text: string; references: ReferenceIndex; bind: (element: HTMLElement | null) => void }) {
  return (
    <ItemCard>
      <ItemCardSection title="Texto de entrega" actions={<CopyButton text={text} label="Copiar o texto de entrega" />}>
        <Markdown source={text.replace(/^## /gm, '### ')} prefix="entrega-" references={references} bind={bind} />
      </ItemCardSection>
    </ItemCard>
  );
}

function stripTitle(markdown: string): string {
  return markdown.replace(/^##+ .*\n/, '').replace(/^### /gm, '#### ');
}
