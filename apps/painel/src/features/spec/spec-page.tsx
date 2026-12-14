import { useEffect, useMemo, useState } from 'react';
import { buildReferences, type ReferenceIndex } from '../../shared/references';
import { useReferencePopover } from '../../shared/ref-popover';
import { useResource, type PlanDetail, type SpecDetail } from '../../shared/api';
import { Markdown } from '../../shared/markdown';
import { onLinkClick } from '../../shared/router';
import { LoopsPanel } from '../../shared/loops-panel';
import { AutonomyPanel } from './autonomy-panel';
import { CancelSection } from './cancel-section';
import { SpecChildren, SpecDetails, SpecReviews } from './spec-sections';
import { specNotices, specState } from './spec-state';
import { ItemHeader } from '../../shared/item-page/item-header';
import { ItemNotices } from '../../shared/item-page/item-notices';
import { ItemStateBand } from '../../shared/item-page/item-state-band';
import { leadOf } from '../../shared/item-page/item-text';
import { ProjectLine } from '../../shared/item-page/project-line';
import { countOf, ItemTabs, useItemTabs, type ItemTabsState } from '../../shared/item-page/item-tabs';
import { CardTabs } from '../../shared/item-page/card-tabs';
import { ItemCard, ItemCardSection } from '../../shared/item-page/item-card';
import card from '../../shared/item-page/item-page.module.css';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { Card } from '../../ui/card/card';
import page from '../../shared/page.module.css';
import styles from './spec-page.module.css';

type View = 'documento' | 'plano';

const SPEC_TABS = [
  { id: 'visao-geral', label: 'Visão geral', titles: ['Objetivo', 'Estado atual', 'Defeito', 'Escopo', 'Premissas e dependências', 'Riscos'] },
  { id: 'requisitos', label: 'Requisitos', titles: ['Requisitos funcionais', 'Requisitos não funcionais', 'Regras de negócio', 'Fluxos', 'Casos de borda', 'Contratos e interfaces', 'Componentes afetados'] },
  { id: 'testes', label: 'Testes e aceite', titles: ['Casos de teste', 'Critérios de aceite'] },
  { id: 'decisoes', label: 'Decisões', titles: ['O que mudou', 'Registro de decisões', 'Pendências', 'Referências', 'Histórico de ajustes'] },
];

function sectionsOf(markdown: string): { title: string; text: string }[] {
  const sections = [{ title: '', lines: [] as string[] }];
  let fenced = false;
  for (const line of markdown.split('\n')) {
    if (line.trimStart().startsWith('```')) fenced = !fenced;
    if (!fenced && line.startsWith('## ')) sections.push({ title: line.slice(3).trim(), lines: [] });
    // O título `# ...` do documento repete o título da página: fica de fora.
    if (!fenced && sections.length === 1 && line.startsWith('# ')) continue;
    sections[sections.length - 1].lines.push(line);
  }
  return sections
    .map(({ title, lines }) => ({ title, text: lines.join('\n') }))
    .filter((section) => section.title !== '' || section.text.trim() !== '');
}

function specTabs(markdown: string): { id: string; label: string; source: string }[] {
  const sections = sectionsOf(markdown);
  const known = new Set(SPEC_TABS.flatMap((tab) => tab.titles));
  return SPEC_TABS.map((tab) => ({
    id: tab.id,
    label: tab.label,
    source: sections
      .filter((section) => (tab.titles.includes(section.title) || (tab.id === 'visao-geral' && !known.has(section.title))))
      .map((section) => section.text)
      .join('\n'),
  })).filter((tab) => tab.source.trim() !== '');
}

function tabFromHash(hash: string, ids: string[]): string {
  const id = hash.replace(/^#/, '');
  return ids.includes(id) ? id : ids[0];
}

/** Status em que a spec ainda pode ser cancelada pelo painel (SPEC-100). */
const CANCELLABLE = ['draft', 'refined', 'approved', 'planned'];

const ANCHORS = { ...Object.fromEntries(SPEC_TABS.map((tab) => [tab.id, 'documento'])), filhos: 'tarefas', detalhes: 'dados', arquivos: 'dados', cancelar: 'dados', aval: 'conducao' };

export function SpecPage({ id, view, version }: { id: string; view: View; version: number }) {
  const spec = useResource<SpecDetail>(`/api/specs/${encodeURIComponent(id)}`, version);
  const itemTabs = useItemTabs('spec', ANCHORS);
  const references = useMemo(() => (spec.kind === 'ready' ? buildReferences(spec.data.markdown, spec.data.tasks, id) : new Map()), [spec, id]);
  if (spec.kind === 'loading') return <LoadingState label={`Carregando ${id}`} rows={8} />;
  if (spec.kind === 'error') return <ErrorState title={`Não foi possível abrir ${id}`} description={spec.message} retryLabel="Tentar de novo" onRetry={spec.retry} />;

  const { meta, tasks, plan, plan_outdated } = spec.data;
  const outdated = plan && plan_outdated;
  const views: { id: View; label: string; show: boolean }[] = [
    { id: 'documento', label: 'Documento', show: true },
    { id: 'plano', label: 'Plano', show: plan },
  ];

  return (
    <div className={page.stack}>
      <ItemHeader level="spec" id={meta.id} status={meta.status} title={meta.title} lead={leadOf(spec.data.markdown, 'Objetivo')}>
        <ProjectLine project={meta.parent} wave={meta.project_wave} />
      </ItemHeader>
      {view === 'plano' ? (
        <>
          <nav className={styles.views} aria-label="Visões da spec">
            {views.filter((item) => item.show).map((item) => (
              <a key={item.id} href={`/specs/${meta.id}${item.id === 'documento' ? '' : `/${item.id}`}`} onClick={onLinkClick} aria-current={view === item.id ? 'page' : undefined}>{item.label}</a>
            ))}
          </nav>
          <PlanView id={meta.id} version={version} references={references} outdated={outdated} status={meta.status} />
        </>
      ) : (
        <SpecDocument spec={spec.data} itemTabs={itemTabs} references={references} plan={plan} onCancelled={spec.retry} />
      )}
    </div>
  );
}

function SpecDocument({ spec, itemTabs, references, plan, onCancelled }: { spec: SpecDetail; itemTabs: ItemTabsState; references: ReferenceIndex; plan: boolean; onCancelled: () => void }) {
  const { meta, tasks, markdown } = spec;
  const tabs = useMemo(() => specTabs(markdown), [markdown]);
  const [active, setActive] = useState(() => tabFromHash(window.location.hash, tabs.map((tab) => tab.id)));
  const selected = tabs.some((tab) => tab.id === active) ? active : tabs[0]?.id;
  const { bind, popover } = useReferencePopover(references);
  const decisions = spec.decisions ?? [];
  const loops = spec.loops ?? [];
  const hasAval = Boolean(spec.autonomy) || decisions.length > 0 || loops.length > 0;
  function select(id: string) {
    setActive(id);
    history.replaceState(history.state, '', '#' + id);
  }
  useEffect(() => {
    const onHashChange = () => setActive(tabFromHash(window.location.hash, tabs.map((tab) => tab.id)));
    window.addEventListener('hashchange', onHashChange);
    return () => window.removeEventListener('hashchange', onHashChange);
  }, [tabs]);
  const reviewing = tasks.filter((task) => (task.pending_reviews ?? 0) > 0);
  const reviews = reviewing.reduce((sum, task) => sum + (task.pending_reviews ?? 0), 0);
  const criteria = (markdown.match(/^\s*[-*]\s+\[[ xX]\]\s+\**CA-/gm) ?? []).length;
  const documentHint = [`${tabs.length} ${tabs.length === 1 ? 'parte' : 'partes'}`, criteria > 0 ? `${criteria} ${criteria === 1 ? 'critério' : 'critérios'}` : ''].filter(Boolean).join(' · ');
  const document = (
    <>
      <ItemCard>
        <ItemCardSection title="Documento" hint={documentHint} actions={plan ? <a href={`/specs/${meta.id}/plano`} onClick={onLinkClick}>Abrir o plano</a> : undefined}>
          {tabs.length > 0 ? (
            <CardTabs
              label="Partes da spec"
              tabs={tabs.map((tab) => ({ id: tab.id, label: tab.label, panel: <Markdown source={tab.source} references={references} bind={bind} /> }))}
              value={selected}
              onChange={select}
            />
          ) : (
            <p className={card.muted}>Documento vazio.</p>
          )}
        </ItemCardSection>
      </ItemCard>
    </>
  );
  const aval = (
    <ItemCard>
      {hasAval ? (
        <>
          <AutonomyPanel status={meta.status} autonomy={spec.autonomy ?? null} decisions={decisions} />
          <LoopsPanel loops={loops} spec={meta.id} linkTasks />
        </>
      ) : (
        <ItemCardSection title="Aval da spec" hint="sem aval">
          <p className={card.muted}>Sem aval: o agente espera você a cada portão.</p>
        </ItemCardSection>
      )}
    </ItemCard>
  );
  const data = (
    <ItemCard>
      <SpecDetails meta={meta} path={spec.path} />
      {CANCELLABLE.includes(meta.status) && !spec.archived ? (
        <ItemCardSection title="Cancelar a spec" headingId="cancelar">
          <CancelSection id={meta.id} onCancelled={onCancelled} />
        </ItemCardSection>
      ) : null}
    </ItemCard>
  );
  return (
    <>
      <ItemNotices notices={specNotices(spec)} />
      <ItemStateBand state={specState(spec)} onReveal={itemTabs.select} />
      <ItemTabs
        state={itemTabs}
        level="spec"
        facts={{ hasTasks: tasks.length > 0 }}
        label="Abas da spec"
        tabs={[
          tasks.length > 0 ? { id: 'tarefas', label: 'Tarefas', count: countOf(tasks.length), panel: <SpecChildren meta={meta} tasks={tasks} /> } : null,
          { id: 'documento', label: 'Documento', panel: document },
          reviews > 0 ? { id: 'evidencias', label: 'Evidências', count: countOf(reviews), panel: <SpecReviews meta={meta} tasks={tasks} /> } : null,
          { id: 'conducao', label: 'Condução e aval', panel: aval },
          { id: 'dados', label: 'Dados', panel: data },
        ]}
      />
      {popover}
    </>
  );
}

function PlanView({ id, version, references, outdated, status }: { id: string; version: number; references: ReferenceIndex; outdated: boolean; status: string }) {
  const plan = useResource<PlanDetail>(`/api/planos/${encodeURIComponent(id)}`, version);
  const { bind, popover } = useReferencePopover(references);
  if (plan.kind === 'loading') return <LoadingState label="Carregando o plano" rows={6} />;
  if (plan.kind === 'error') return <ErrorState title="Nenhum plano aberto" description="O plano só existe entre o planejamento e a aprovação." retryLabel="Tentar de novo" onRetry={plan.retry} />;
  return (
    <div className={page.docLayout}>
      <Card as="article" className={page.docMain}>
        <Markdown source={plan.data.markdown} references={references} bind={bind} />
      </Card>
      <aside className={page.docAside}>
        {outdated ? (
          <>
            <p className={page.asideTitle}>Plano desatualizado</p>
            <p className={styles.note}>
              {status === 'approved'
                ? 'A spec mudou depois deste plano, e ele não cobre a versão aprovada. Um plano novo precisa ser criado.'
                : 'A spec mudou depois deste plano e espera uma nova aprovação. A spec precisa ser aprovada antes de o plano ser refeito.'}
            </p>
          </>
        ) : (
          <>
            <p className={page.asideTitle}>Revisão</p>
            <p className={styles.note}>Aprovar o plano cria e detalha as tarefas. O painel só mostra o plano; a aprovação acontece pelo chat.</p>
          </>
        )}
      </aside>
      {popover}
    </div>
  );
}
