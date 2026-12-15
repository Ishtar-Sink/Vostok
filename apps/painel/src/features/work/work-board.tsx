import { onLinkClick } from '../../shared/router';
import { workHref, type WorkParams } from '../../shared/work-address';
import { LevelChip } from '../../shared/work-item/level-chip';
import { Badge } from '../../ui/badge/badge';
import { CardLink } from '../../ui/card-link/card-link';
import { WorkId } from './work-frame';
import type { Work, WorkRow } from './work-rows';
import styles from './work-board.module.css';

export const BOARD_LIMIT = 30;

const TASK_COLUMNS: [string, string][] = [
  ['blocked', 'Bloqueadas'],
  ['awaiting_review', 'Aguardando conferência'],
  ['pending', 'Aguardando aprovação'],
  ['executed', 'Prontas para finalizar'],
  ['in_progress', 'Em execução'],
  ['validating', 'Validando'],
  ['queued', 'Na fila'],
  ['approved', 'Aprovadas'],
  ['done', 'Concluídas'],
  ['cancelled', 'Canceladas'],
];

const SPEC_COLUMNS: [string, string][] = [
  ['refined', 'Aguardando aprovação'],
  ['approved', 'Aprovadas'],
  ['planned', 'Planejadas'],
  ['draft', 'Rascunhos'],
  ['implemented', 'Implementadas'],
  ['archived', 'Arquivadas'],
  ['cancelled', 'Canceladas'],
];

interface BoardColumnData {
  status: string;
  label: string;
  rows: WorkRow[];
}

function BoardCard({ row }: { row: WorkRow }) {
  return (
    <li>
      <CardLink href={row.href} onClick={onLinkClick} className={styles.card}>
        <span className={styles.cardTop}>
          <LevelChip level={row.level} />
          <WorkId>{row.id}</WorkId>
          {row.archived ? <Badge tone="neutral">Arquivada</Badge> : null}
        </span>
        <span className={styles.cardTitle}>{row.title}</span>
        {row.pendency ? <span className={styles.cardNote}>{row.pendency}</span> : null}
      </CardLink>
    </li>
  );
}

function BoardColumn({ column, params }: { column: BoardColumnData; params: WorkParams }) {
  const title = `${column.label} (${String(column.rows.length)})`;
  return (
    <section className={styles.column}>
      <h2 className={styles.columnTitle}>{title}</h2>
      <ul aria-label={column.label} className={styles.cards}>
        {column.rows.slice(0, BOARD_LIMIT).map((row) => (
          <BoardCard key={row.key} row={row} />
        ))}
      </ul>
      {column.rows.length > BOARD_LIMIT ? (
        <a href={workHref({ ...params, view: 'lista' })} onClick={onLinkClick}>{`Ver todas (${String(column.rows.length)}) na Lista`}</a>
      ) : null}
    </section>
  );
}

export function WorkBoard({ work, params }: { work: Work; params: WorkParams }) {
  const order = params.level === 'tarefas' ? TASK_COLUMNS : SPEC_COLUMNS;
  const columns = order.map(([status, label]) => ({ status, label, rows: work.list.filter((row) => row.status === status) }));
  const shown = columns.filter((column) => column.rows.length > 0);
  const empty = columns.filter((column) => column.rows.length === 0).map((column) => column.label);
  return (
    <>
      <div className={styles.board}>
        {shown.map((column) => (
          <BoardColumn key={column.status} column={column} params={params} />
        ))}
      </div>
      {empty.length > 0 ? <p className={styles.empty}>{`Sem itens: ${empty.join(', ')}.`}</p> : null}
    </>
  );
}
