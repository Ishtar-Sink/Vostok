import { useState } from 'react';
import { ProgressRing } from '../../shared/work-item/progress-ring';
import { StatusBadge } from '../../shared/work-item/status-badge';
import { navigate } from '../../shared/router';
import { SubtaskProgress } from '../task/subtasks/subtask-progress';
import { DataTable, type Column } from '../../ui/data-table/data-table';
import { ActionText, ItemCell, OpenLink, WorkTable } from './work-frame';
import styles from './work-views.module.css';
import { isHeading, MAX_ROWS, progressText, sortRows, type SortKey, type SortState, type Work, type WorkRow } from './work-rows';
import { childRows } from './work-subtasks';
import { isWaveDone } from './work-waves';

interface ExpandedLevels {
  expandSpecs: boolean;
  expandStories?: boolean;
}

function startsOpen(row: WorkRow, { expandSpecs, expandStories = false }: ExpandedLevels): boolean {
  if (row.level === 'wave') return !isWaveDone(row.done, row.total);
  return row.level === 'project' || (row.level === 'spec' && expandSpecs) || (row.level === 'story' && expandStories);
}

export const STATUS_COLUMN: Column<WorkRow> = {
  id: 'status',
  header: 'Status',
  width: '160px',
  cell: (row) => (isHeading(row) ? null : <StatusBadge status={row.status} label={row.statusLabel} tone={row.tone} archived={row.archived} />),
};

/** Progresso: o anel e, em projeto, spec e história, o texto ao lado ("0 de 7 tarefas"); sem tarefas, só o texto; no grupo, "N specs"; na tarefa, só o anel ou, com subtarefas, "3 de 5"; na onda, como no projeto. */
function ProgressCell({ row }: { row: WorkRow }) {
  if (row.level === 'subtask') return null;
  const blocked = row.status === 'blocked';
  if (row.subtasks) return <SubtaskProgress count={row.subtasks} blocked={blocked} />;
  const text = progressText(row);
  if (row.group || (text !== '' && row.total === 0)) return <span className={styles.progressText}>{text}</span>;
  const ring = <ProgressRing done={row.done} total={row.total} blocked={blocked} />;
  if (text === '') return ring;
  return (
    <span className={styles.progress}>
      {ring}
      <span className={styles.progressText}>{text}</span>
    </span>
  );
}

export const PROGRESS_COLUMN: Column<WorkRow> = { id: 'progress', header: 'Progresso', width: '100px', cell: (row) => <ProgressCell row={row} /> };
/** Progresso com o texto ao lado do anel, para as tabelas que listam projetos e specs. */
const WIDE_PROGRESS_COLUMN: Column<WorkRow> = { ...PROGRESS_COLUMN, width: '150px' };
export const PENDENCY_COLUMN: Column<WorkRow> = { id: 'pendency', header: 'Pendência', width: '150px', cell: (row) => (isHeading(row) ? null : row.pendency || '—') };
/** Pendência de tarefa como ação (verbo e cor da tabela "Ação da tarefa"), para a aba Tarefas da spec. */
export const ACTION_COLUMN: Column<WorkRow> = {
  id: 'pendency',
  header: 'Pendência',
  width: '150px',
  cell: (row) => (row.action ? <ActionText action={row.action} place="table" /> : '—'),
};
const OPEN_COLUMN: Column<WorkRow> = { id: 'open', header: 'Abrir', hideHeader: true, width: '140px', cell: (row) => (isHeading(row) ? null : <OpenLink row={row} />) };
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

export function WorkTree({ work, ...expanded }: { work: Work } & ExpandedLevels) {
  const [flipped, setFlipped] = useState<Set<string>>(new Set());
  const isOpen = (row: WorkRow) => flipped.has(row.key) !== startsOpen(row, expanded);
  const toggle = (key: string) => {
    setFlipped((current) => {
      const next = new Set(current);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  };
  const walk = (row: WorkRow): WorkRow[] => [row, ...(isOpen(row) ? childRows(work, row).flatMap(walk) : [])];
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
        rowLevel={(row) => row.depth + 1}
        columns={[
          { id: 'item', header: 'Item', primary: true, width: '370px', cell: (row) => <ItemCell row={row} open={isOpen(row)} onToggle={toggle} /> },
          STATUS_COLUMN,
          WIDE_PROGRESS_COLUMN,
          PENDENCY_COLUMN,
          OPEN_COLUMN,
        ]}
      />
      <LimitNote shown={rows.length} total={all.length} />
    </WorkTable>
  );
}

export function WorkList({ work, caption = 'Lista do trabalho' }: { work: Work; caption?: string }) {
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
        caption={caption}
        rows={rows}
        rowKey={(row) => row.key}
        rowHref={(row) => row.href}
        columns={[
          { id: 'item', header: 'Item', primary: true, width: tasks ? '332px' : '370px', cell: (row) => <ItemCell row={row} withParent /> },
          ...(tasks ? [...TASK_LIST_COLUMNS, ...taskColumns] : [STATUS_COLUMN, WIDE_PROGRESS_COLUMN, PENDENCY_COLUMN]),
          OPEN_COLUMN,
        ]}
      />
      <LimitNote shown={rows.length} total={work.list.length} />
    </WorkTable>
  );
}
