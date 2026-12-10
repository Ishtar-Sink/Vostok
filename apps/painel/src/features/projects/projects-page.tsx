import { useState } from 'react';
import { useResource, type Overview, type ProjectList } from '../../shared/api';
import { ProgressRing } from '../../shared/work-item/progress-ring';
import { StatusBadge } from '../../shared/work-item/status-badge';
import { DataTable } from '../../ui/data-table/data-table';
import { EmptyState } from '../../ui/empty-state/empty-state';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { ItemCell, TitleCell, WorkFrame, WorkTable } from '../work/work-frame';
import { buildWork, treeCounts, type WorkRow, type WorkState } from '../work/work-rows';

function visibleRows(work: ReturnType<typeof buildWork>, open: Set<string>): WorkRow[] {
  const walk = (row: WorkRow): WorkRow[] => [row, ...(open.has(row.key) ? work.childrenOf(row.key).flatMap(walk) : [])];
  return work.roots.flatMap(walk);
}

export function ProjectsPage({ version }: { version: number }) {
  const projects = useResource<ProjectList>('/api/projetos', version);
  const overview = useResource<Overview>('/api/visao', version);
  const [state, setState] = useState<WorkState>('ativas');
  const [open, setOpen] = useState<Set<string>>(new Set());
  const toggle = (key: string) => setOpen((current) => {
    const next = new Set(current);
    if (!next.delete(key)) next.add(key);
    return next;
  });
  if (projects.kind === 'loading' || overview.kind === 'loading') return <LoadingState label="Carregando o trabalho" rows={6} />;
  if (projects.kind === 'error') return <ErrorState title="Não foi possível ler o harness" description={projects.message} retryLabel="Tentar de novo" onRetry={projects.retry} />;
  if (overview.kind === 'error') return <ErrorState title="Não foi possível ler o harness" description={overview.message} retryLabel="Tentar de novo" onRetry={overview.retry} />;

  const all = projects.data.projects;
  const counts = treeCounts(all, overview.data);
  const rows = visibleRows(buildWork(all, overview.data, state), open);

  return (
    <WorkFrame view="arvore" state={state} onStateChange={setState} counts={counts}>
      <WorkTable>
      <DataTable
        caption="Árvore do trabalho"
        rows={rows}
        rowKey={(row) => row.key}
        rowHref={(row) => row.href}
        empty={<EmptyState title="Nenhum projeto aqui" description="Troque o filtro ou crie um projeto pelo chat." />}
        columns={[
          { id: 'item', header: 'Item', primary: true, width: '260px', cell: (row) => <ItemCell row={row} open={open.has(row.key)} onToggle={toggle} /> },
          { id: 'title', header: 'Título', cell: (row) => <TitleCell row={row} /> },
          { id: 'status', header: 'Status', width: '190px', cell: (row) => <StatusBadge status={row.status} label={row.statusLabel} tone={row.tone} /> },
          { id: 'progress', header: 'Progresso', width: '120px', cell: (row) => <ProgressRing done={row.done} total={row.total} blocked={row.status === 'blocked'} /> },
        ]}
      />
      </WorkTable>
    </WorkFrame>
  );
}
