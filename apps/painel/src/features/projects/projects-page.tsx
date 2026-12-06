import { useState } from 'react';
import { useResource, type ProjectList } from '../../shared/api';
import { onLinkClick } from '../../shared/router';
import { Badge } from '../../ui/badge/badge';
import { DataTable, PrimaryCell, ProgressCell } from '../../ui/data-table/data-table';
import { EmptyState } from '../../ui/empty-state/empty-state';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { PageHeader } from '../../ui/page-header/page-header';
import { byStatusText, projectStatusLabel, projectStatusTone } from './project-status';
import styles from './projects-page.module.css';

const FILTERS = [
  { id: 'abertos', label: 'Abertos' },
  { id: 'arquivados', label: 'Arquivados' },
  { id: 'todos', label: 'Todos' },
] as const;

export function ProjectsPage({ version }: { version: number }) {
  const projects = useResource<ProjectList>('/api/projetos', version);
  const [filter, setFilter] = useState<(typeof FILTERS)[number]['id']>('abertos');
  if (projects.kind === 'loading') return <LoadingState label="Carregando os projetos" rows={6} />;
  if (projects.kind === 'error') return <ErrorState title="Não foi possível ler o harness" description={projects.message} retryLabel="Tentar de novo" onRetry={projects.retry} />;

  const all = projects.data.projects;
  const open = all.filter((project) => !project.archived);
  const archived = all.filter((project) => project.archived);
  const rows = filter === 'abertos' ? open : filter === 'arquivados' ? archived : all;
  const counts = { abertos: open.length, arquivados: archived.length, todos: all.length };

  return (
    <>
      <PageHeader eyebrow="Projetos" title="Projetos" subtitle="Iniciativas que reúnem várias specs, do rascunho ao fechamento." />
      <div className={styles.filters} role="group" aria-label="Filtrar projetos">
        {FILTERS.map((item) => (
          <button key={item.id} type="button" aria-pressed={filter === item.id} onClick={() => setFilter(item.id)}>
            {item.label} <span>{counts[item.id]}</span>
          </button>
        ))}
      </div>
      <DataTable
        caption="Projetos"
        rows={rows}
        rowKey={(row) => row.id}
        rowHref={(row) => `/projetos/${row.id}`}
        empty={<EmptyState title="Nenhum projeto aqui" description="Troque o filtro ou crie um projeto pelo chat." />}
        columns={[
          { id: 'project', header: 'Projeto', primary: true, cell: (row) => <PrimaryCell id={row.id} title={row.title} href={`/projetos/${row.id}`} onClick={onLinkClick} /> },
          { id: 'specs', header: 'Specs', width: '80px', align: 'end', cell: (row) => row.specs_total },
          { id: 'by-status', header: 'Por status', cell: (row) => byStatusText(row.by_status) },
          { id: 'progress', header: 'Tarefas', width: '150px', cell: (row) => <ProgressCell done={row.tasks_done} total={row.tasks_total} /> },
          {
            id: 'status',
            header: 'Status',
            width: '140px',
            cell: (row) => (
              <span className={styles.status}>
                <Badge tone={projectStatusTone(row.status)}>{projectStatusLabel(row.status)}</Badge>
              </span>
            ),
          },
        ]}
      />
    </>
  );
}
