import { useState } from 'react';
import { ProgressRing } from '../../shared/work-item/progress-ring';
import { StatusBadge } from '../../shared/work-item/status-badge';
import { navigate } from '../../shared/router';
import { DataTable, type Column } from '../../ui/data-table/data-table';
import { ItemCell, OpenLink, WorkTable } from './work-frame';
import styles from './work-views.module.css';
import { MAX_ROWS, sortRows, type SortKey, type SortState, type Work, type WorkRow } from './work-rows';

const startsOpen = (row: WorkRow, expandSpecs: boolean) => row.level === 'project' || (row.level === 'spec' && expandSpecs);

export const STATUS_COLUMN: Column<WorkRow> = {
  id: 'status',
  header: 'Status',
  width: '160px',
  cell: (row) => <StatusBadge status={row.status} label={row.statusLabel} tone={row.tone} archived={row.archived} />,
};
export const PROGRESS_COLUMN: Column<WorkRow> = {
  id: 'progress',
  header: 'Progresso',
  width: '100px',
  cell: (row) => <ProgressRing done={row.done} total={row.total} blocked={row.status === 'blocked'} />,
};
export const PENDENCY_COLUMN: Column<WorkRow> = { id: 'pendency', header: 'Pendência', width: '150px', cell: (row) => row.pendency || '—' };
const OPEN_COLUMN: Column<WorkRow> = { id: 'open', header: 'Abrir', hideHeader: true, width: '140px', cell: (row) => <OpenLink row={row} /> };
/** Larguras da Lista do nível Tarefas: com Onda e Persona são sete colunas, que cabem em 966 px. */
const TASK_LIST_COLUMNS: Column<WorkRow>[] = [
  { ...STATUS_COLUMN, width: '138px' },
  { ...PROGRESS_COLUMN, width: '84px' },
  { ...PENDENCY_COLUMN, width: '92px' },
];

/** Aviso do corte: a tabela mostra até MAX_ROWS linhas e diz como ver o resto. */
function LimitNote({ shown, total }: { shown: number; total: number }) {
  return total > shown ? <p className={styles.limit}>{`Mostrando ${String(shown)} de ${String(total)} linhas. Use a busca ou um filtro para ver o resto.`}</p> : null;
}

export function WorkTree({ work, expandSpecs }: { work: Work; expandSpecs: boolean }) {
  const [flipped, setFlipped] = useState<Set<string>>(new Set());
  const isOpen = (row: WorkRow) => flipped.has(row.key) !== startsOpen(row, expandSpecs);
  const toggle = (key: string) => {
    setFlipped((current) => {
      const next = new Set(current);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  };
  const walk = (row: WorkRow): WorkRow[] => [row, ...(isOpen(row) ? work.childrenOf(row.key).flatMap(walk) : [])];
  const all = work.roots.flatMap(walk);
  const rows = all.slice(0, MAX_ROWS);
  return (
    <WorkTable>
      <DataTable
        caption="Árvore do trabalho"
        rows={rows}
        rowKey={(row) => row.key}
        onRowActivate={(row) => {
          if (row.hasChildren) toggle(row.key);
          else navigate(row.href);
        }}
        rowExpanded={(row) => (row.hasChildren ? isOpen(row) : undefined)}
        columns={[
          { id: 'item', header: 'Item', primary: true, width: '420px', cell: (row) => <ItemCell row={row} open={isOpen(row)} onToggle={toggle} /> },
          STATUS_COLUMN,
          PROGRESS_COLUMN,
          PENDENCY_COLUMN,
          OPEN_COLUMN,
        ]}
      />
      <LimitNote shown={rows.length} total={all.length} />
    </WorkTable>
  );
}

export function WorkList({ work }: { work: Work }) {
  const [sort, setSort] = useState<SortState | null>(null);
  const rows = sortRows(work.list, sort).slice(0, MAX_ROWS);
  const tasks = work.list.some((row) => row.level === 'task');
  const toggleSort = (key: SortKey) => {
    setSort((current) => {
      if (current?.key !== key) return { key, direction: 'ascending' };
      if (current.direction === 'ascending') return { key, direction: 'descending' };
      return null;
    });
  };
  const direction = (key: SortKey) => (sort?.key === key ? sort.direction : 'none');
  const taskColumns: Column<WorkRow>[] = [
    { id: 'wave', header: 'Onda', width: '60px', sort: { direction: direction('wave'), onToggle: () => toggleSort('wave') }, cell: (row) => row.wave || '—' },
    { id: 'persona', header: 'Persona', width: '119px', sort: { direction: direction('persona'), onToggle: () => toggleSort('persona') }, cell: (row) => row.persona || '—' },
  ];
  return (
    <WorkTable tight={tasks}>
      <DataTable
        caption="Lista do trabalho"
        rows={rows}
        rowKey={(row) => row.key}
        rowHref={(row) => row.href}
        columns={[
          { id: 'item', header: 'Item', primary: true, width: tasks ? '332px' : '420px', cell: (row) => <ItemCell row={row} withParent /> },
          ...(tasks ? [...TASK_LIST_COLUMNS, ...taskColumns] : [STATUS_COLUMN, PROGRESS_COLUMN, PENDENCY_COLUMN]),
          OPEN_COLUMN,
        ]}
      />
      <LimitNote shown={rows.length} total={work.list.length} />
    </WorkTable>
  );
}
