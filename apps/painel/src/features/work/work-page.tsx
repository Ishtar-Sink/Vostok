import { useEffect, useState } from 'react';
import { useResource, type ProjectList } from '../../shared/api';
import type { OverviewWithQuick } from '../../shared/api-quick';
import { ItemNotices } from '../../shared/item-page/item-notices';
import { navigate, writeSearchParam } from '../../shared/router';
import { workHref, type WorkParams } from '../../shared/work-address';
import { Button } from '../../ui/button/button';
import { EmptyState } from '../../ui/empty-state/empty-state';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { PageHeader } from '../../ui/page-header/page-header';
import { WorkControls } from './work-controls';
import styles from './work-frame.module.css';
import { buildWork, stateCounts } from './work-rows';
import { WorkBoard } from './work-board';
import { QUICK_TITLE, withQuick } from './work-quick';
import { hasStories, storyNotices } from './work-stories';
import { WorkList, WorkTree } from './work-views';

const plural = (count: number, one: string, many: string) => `${String(count)} ${count === 1 ? one : many}`;

export function WorkPage({ params, version }: { params: WorkParams; version: number }) {
  const overview = useResource<OverviewWithQuick>('/api/visao', version);
  const projects = useResource<ProjectList>('/api/projetos', version);
  const [search, setSearch] = useState(params.search);
  useEffect(() => {
    setSearch(params.search);
  }, [params.search]);

  if (overview.kind === 'loading' || projects.kind === 'loading') return <LoadingState label="Carregando o trabalho" rows={6} />;
  if (overview.kind === 'error') return <ErrorState title="Não foi possível ler o harness" description={overview.message} retryLabel="Tentar de novo" onRetry={overview.retry} />;
  if (projects.kind === 'error') return <ErrorState title="Não foi possível ler o harness" description={projects.message} retryLabel="Tentar de novo" onRetry={projects.retry} />;

  const current = { ...params, search };
  const work = withQuick(buildWork(projects.data.projects, overview.data, current), overview.data.avulsas, current);
  const quick = work.quick ?? [];
  const showsTree = params.view === 'arvore' && work.roots.length > 0;
  const empty = work.list.length === 0 && quick.length === 0 && !showsTree;
  const onSearch = (text: string) => {
    setSearch(text);
    writeSearchParam('busca', text.trim() === '' ? null : text.trim());
  };
  const clear = () => {
    setSearch('');
    navigate(workHref({ view: params.view, level: params.level }));
  };

  return (
    <>
      <PageHeader title="Trabalho" />
      <ItemNotices notices={storyNotices(overview.data)} />
      <WorkControls params={current} counts={stateCounts(overview.data, projects.data.projects)} onSearch={onSearch} withStories={hasStories(overview.data)} />
      <p className={styles.summary}>{`${plural(work.specs, 'spec', 'specs')} · ${plural(work.tasks, 'tarefa', 'tarefas')}`}</p>
      {empty ? (
        <EmptyState title="Nenhum item com estes filtros" description="Troque os filtros ou limpe a busca." action={<Button variant="secondary" onClick={clear}>Limpar filtros</Button>} />
      ) : null}
      {showsTree ? <WorkTree key={params.level} work={work} expandSpecs={params.level !== 'specs'} expandStories={params.level === 'tarefas'} /> : null}
      {work.list.length > 0 && params.view === 'lista' ? <WorkList work={work} /> : null}
      {work.list.length > 0 && params.view === 'quadro' ? <WorkBoard work={work} params={current} /> : null}
      {quick.length > 0 && params.view !== 'arvore' ? (
        <section aria-labelledby="tarefas-avulsas">
          <h2 id="tarefas-avulsas" className={styles.groupTitle}>{QUICK_TITLE}</h2>
          {params.view === 'lista' ? <WorkList work={{ ...work, list: quick }} caption={QUICK_TITLE} /> : <WorkBoard work={{ ...work, list: quick }} params={{ ...current, level: 'tarefas' }} />}
        </section>
      ) : null}
    </>
  );
}
