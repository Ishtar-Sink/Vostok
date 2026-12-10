import { useState } from 'react';
import { useResource, type Overview, type ProjectList } from '../../shared/api';
import { LevelChip } from '../../shared/work-item/level-chip';
import { ProgressRing } from '../../shared/work-item/progress-ring';
import { StatusBadge } from '../../shared/work-item/status-badge';
import { DataTable } from '../../ui/data-table/data-table';
import { EmptyState } from '../../ui/empty-state/empty-state';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { ParentLink, TitleCell, WorkFrame, WorkId, WorkTable } from '../work/work-frame';
import { buildWork, type WorkState } from '../work/work-rows';

const STATES: WorkState[] = ['ativas', 'arquivadas', 'canceladas', 'todas'];

export function SpecsPage({ version }: { version: number }) {
  const overview = useResource<Overview>('/api/visao', version);
  const projects = useResource<ProjectList>('/api/projetos', version);
  const [state, setState] = useState<WorkState>('ativas');
  if (overview.kind === 'loading' || projects.kind === 'loading') return <LoadingState label="Carregando o trabalho" rows={6} />;
  if (overview.kind === 'error') return <ErrorState title="Não foi possível ler o harness" description={overview.message} retryLabel="Tentar de novo" onRetry={overview.retry} />;
  if (projects.kind === 'error') return <ErrorState title="Não foi possível ler o harness" description={projects.message} retryLabel="Tentar de novo" onRetry={projects.retry} />;

  const all = projects.data.projects;
  const countOf = (target: WorkState) => buildWork(all, overview.data, target).list.filter((row) => row.level === 'spec').length;
  const counts = Object.fromEntries(STATES.map((target) => [target, countOf(target)]));

  return (
    <WorkFrame view="lista" state={state} onStateChange={setState} states={STATES} counts={counts}>
      <WorkTable>
      <DataTable
        caption="Todos os itens"
        rows={buildWork(all, overview.data, state).list}
        rowKey={(row) => row.key}
        rowHref={(row) => row.href}
        empty={<EmptyState title="Nenhuma spec aqui" description="Troque o filtro ou crie uma spec pelo chat." />}
        columns={[
          { id: 'level', header: 'Nível', width: '130px', primary: true, cell: (row) => <LevelChip level={row.level} /> },
          { id: 'id', header: 'ID', width: '120px', cell: (row) => <WorkId>{row.id}</WorkId> },
          { id: 'title', header: 'Título', cell: (row) => <TitleCell row={row} /> },
          { id: 'parent', header: 'Pai', width: '110px', cell: (row) => <ParentLink row={row} /> },
          { id: 'progress', header: 'Progresso', width: '120px', cell: (row) => <ProgressRing done={row.done} total={row.total} /> },
          { id: 'status', header: 'Status', width: '190px', cell: (row) => <StatusBadge status={row.status} label={row.statusLabel} tone={row.tone} /> },
        ]}
      />
      </WorkTable>
    </WorkFrame>
  );
}
