import { useResource, type ProjectDetail } from '../../shared/api';
import { ChildRows } from '../../shared/item-page/child-rows';
import { ItemHeader } from '../../shared/item-page/item-header';
import { ItemStateBand } from '../../shared/item-page/item-state-band';
import { countOf, ItemTabs, useItemTabs } from '../../shared/item-page/item-tabs';
import { leadOf } from '../../shared/item-page/item-text';
import { LoopsPanel } from '../../shared/loops-panel';
import { Markdown } from '../../shared/markdown';
import { ItemCard, ItemCardSection } from '../../shared/item-page/item-card';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { projectStatusLabel, projectStatusTone } from '../projects/project-status';
import { AutonomySection, PendenciesSection, ProjectFiles, WavesSection } from './project-aside';
import { groupByWave, projectState } from './project-state';
import page from '../../shared/page.module.css';
import styles from './project-page.module.css';

const NOT_FOUND = 'Não encontrado.';
const ANCHORS = { brief: 'documento', ordem: 'documento', filhas: 'specs', filhos: 'specs', canceladas: 'specs', arquivos: 'dados', aval: 'conducao' };

function groupLabel(title: string): string {
  if (title === '') return 'Specs filhas';
  return title === 'Sem onda' ? 'Specs sem onda' : `Specs da onda ${title.replace('Onda ', '')}`;
}

export function ProjectPage({ id, version }: { id: string; version: number }) {
  const project = useResource<ProjectDetail>(`/api/projetos/${encodeURIComponent(id)}`, version);
  const tabs = useItemTabs('project', ANCHORS);
  if (project.kind === 'loading') return <LoadingState label="Carregando o projeto" rows={8} />;
  if (project.kind === 'error') {
    return project.message === NOT_FOUND ? (
      <ErrorState title="Projeto não encontrado" description={`Nenhum projeto ${id} neste harness.`} />
    ) : (
      <ErrorState title="Não foi possível ler o projeto" description={project.message} retryLabel="Tentar de novo" onRetry={project.retry} />
    );
  }

  const { meta, children, loops, autonomy, pendencies, waves } = project.data;
  const cancelled = project.data.cancelled ?? [];
  const state = projectState(project.data);
  const specs = (
    <>
      {groupByWave(children, waves).map((group) => (
        <div key={group.title || 'filhas'}>
          {group.title ? <h3 className={styles.subTitle}>{group.title}</h3> : null}
          <ChildRows
            label={groupLabel(group.title)}
            rows={group.children.map((child) => ({ level: 'spec', id: child.id, title: child.title, href: `/specs/${child.id}`, detail: `${String(child.tasks_done)} de ${String(child.tasks_total)}`, status: child.status, progress: { done: child.tasks_done, total: child.tasks_total } }))}
          />
        </div>
      ))}
      {cancelled.length > 0 ? (
        <>
          <h3 className={styles.subTitle}>Canceladas</h3>
          <ChildRows label="Canceladas" rows={cancelled.map((item) => ({ level: 'spec', id: item.id, title: item.title, href: `/specs/${item.id}`, detail: item.reason || '—', status: 'cancelled' }))} />
        </>
      ) : null}
    </>
  );
  const wavesCount = waves.length;
  const document = (
    <ItemCard>
      <ItemCardSection title="Brief" headingId="brief">
        <Markdown source={project.data.brief} untrusted />
      </ItemCardSection>
      <ItemCardSection title="Ordem das specs" hint={`${wavesCount} ${wavesCount === 1 ? 'onda' : 'ondas'}`} headingId="ordem">
        <WavesSection waves={waves} />
      </ItemCardSection>
    </ItemCard>
  );
  const aval = (
    <ItemCard>
      <ItemCardSection title="Aval do projeto">
        <AutonomySection autonomy={autonomy} />
      </ItemCardSection>
      <LoopsPanel loops={loops} spec={meta.id} linkTasks={false} />
    </ItemCard>
  );
  return (
    <div className={page.stack}>
      <ItemHeader level="project" id={meta.id} status={meta.status} statusLabel={projectStatusLabel(meta.status)} statusTone={projectStatusTone(meta.status)} title={meta.title} lead={leadOf(project.data.brief)} />
      <ItemStateBand state={state} onReveal={tabs.select} />
      <ItemTabs
        state={tabs}
        level="project"
        label="Abas do projeto"
        tabs={[
          children.length > 0 || cancelled.length > 0 ? { id: 'specs', label: 'Specs', count: countOf(children.length + cancelled.length), panel: specs } : null,
          { id: 'documento', label: 'Documento', panel: document },
          { id: 'pendencias', label: 'Pendências', count: countOf(pendencies.length), panel: <ItemCard><ItemCardSection title="Pendências" hint={String(pendencies.length)}><PendenciesSection items={pendencies} /></ItemCardSection></ItemCard> },
          { id: 'conducao', label: 'Condução e aval', panel: aval },
          { id: 'dados', label: 'Dados', panel: <ItemCard><ItemCardSection title="Dados e arquivos" headingId="arquivos"><ProjectFiles meta={meta} path={project.data.path} /></ItemCardSection></ItemCard> },
        ]}
      />
    </div>
  );
}
