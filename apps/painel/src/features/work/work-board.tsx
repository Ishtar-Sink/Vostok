import { onLinkClick } from '../../shared/router';
import { showArchivedBadge } from '../../shared/status';
import { workHref, type WorkParams } from '../../shared/work-address';
import { LevelChip } from '../../shared/work-item/level-chip';
import { ProgressRing } from '../../shared/work-item/progress-ring';
import { SubtaskProgress } from '../task/subtasks/subtask-progress';
import { Badge } from '../../ui/badge/badge';
import { CardLink } from '../../ui/card-link/card-link';
import { ActionText, ToneText, WorkId } from './work-frame';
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

/** Só a tarefa avulsa é promovida: a coluna entra quando há uma, para não aparecer como vazia nas specs. */
const PROMOTED_COLUMN: [string, string] = ['promoted', 'Promovidas'];

const SPEC_COLUMNS: [string, string][] = [
  ['refined', 'Aguardando aprovação'],
  ['approved', 'Aprovadas'],
  ['planned', 'Planejadas'],
  ['draft', 'Rascunhos'],
  ['implemented', 'Implementadas'],
  ['archived', 'Arquivadas'],
  ['cancelled', 'Canceladas'],
];

const STORY_COLUMNS: [string, string][] = [
  ['ready', 'Prontas para o aceite'],
  ['rejected', 'Em correção'],
  ['in_progress', 'Em execução'],
  ['held', 'À espera de aceite'],
  ['planned', 'A fazer'],
  ['accepted', 'Aceitas'],
  ['cancelled', 'Canceladas'],
];

interface BoardColumnData {
  status: string;
  label: string;
  rows: WorkRow[];
}

/** O ID do item com os dos níveis acima dele. */
const fullId = (row: WorkRow) => [row.parent, row.story, row.id].filter(Boolean).join(' · ');

/** Linha de cima do cartão: spec, história, tarefa, onda e progresso das subtarefas na tarefa; ID e anel com "n/m" na spec e na história, que leva a marca do nível. */
function CardTop({ row }: { row: WorkRow }) {
  if (row.level === 'task') {
    return (
      <>
        <WorkId>{fullId(row)}</WorkId>
        {row.wave ? <span className={styles.wave}>{`onda ${row.wave}`}</span> : null}
        {row.subtasks ? <SubtaskProgress count={row.subtasks} blocked={row.status === 'blocked'} size={18} /> : null}
      </>
    );
  }
  return (
    <>
      {row.level === 'story' ? <LevelChip level="story" /> : null}
      <WorkId>{row.level === 'story' ? fullId(row) : row.id}</WorkId>
      {row.total > 0 ? (
        <span className={styles.progress}>
          <ProgressRing done={row.done} total={row.total} size={18} />
          {`${String(row.done)}/${String(row.total)}`}
        </span>
      ) : null}
    </>
  );
}

/** Texto de ação ou de pendência do cartão: só o que espera o usuário, em vermelho no bloqueio e em roxo nas demais. */
function CardNote({ row }: { row: WorkRow }) {
  if (row.action) {
    return row.action.cardText === null ? null : (
      <span className={styles.note}>
        <ActionText action={row.action} place="card" />
      </span>
    );
  }
  if (row.pendency !== '' && row.pendencyTone !== undefined && row.pendencyTone !== 'muted') {
    return (
      <span className={styles.note}>
        <ToneText tone={row.pendencyTone}>{row.pendency}</ToneText>
      </span>
    );
  }
  return null;
}

function BoardCard({ row }: { row: WorkRow }) {
  return (
    <li>
      <CardLink href={row.href} onClick={onLinkClick} className={styles.card}>
        <span className={styles.cardTop}>
          <CardTop row={row} />
          {showArchivedBadge(row.status, row.archived) ? <Badge tone="neutral">Arquivada</Badge> : null}
        </span>
        <span className={styles.cardTitle}>{row.title}</span>
        <CardNote row={row} />
      </CardLink>
    </li>
  );
}

function BoardColumn({ column, params }: { column: BoardColumnData; params: WorkParams }) {
  return (
    <section className={styles.column}>
      <h2 className={styles.columnHead}><span>{column.label}</span><Badge tone="neutral">{String(column.rows.length)}</Badge></h2>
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

function columnsOf(level: WorkParams['level'], rows: WorkRow[]): [string, string][] {
  if (level === 'specs') return SPEC_COLUMNS;
  if (level === 'historias') return STORY_COLUMNS;
  return rows.some((row) => row.status === PROMOTED_COLUMN[0]) ? [...TASK_COLUMNS, PROMOTED_COLUMN] : TASK_COLUMNS;
}

export function WorkBoard({ work, params }: { work: Work; params: WorkParams }) {
  const columns = columnsOf(params.level, work.list).map(([status, label]) => ({ status, label, rows: work.list.filter((row) => row.status === status) }));
  const shown = columns.filter((column) => column.rows.length > 0);
  const empty = columns.filter((column) => column.rows.length === 0).map((column) => column.label);
  return (
    <>
      <div className={styles.board}>
        {shown.map((column) => (
          <BoardColumn key={column.status} column={column} params={params} />
        ))}
      </div>
      {empty.length > 0 ? <p className={styles.empty}>{`Colunas vazias: ${empty.join(', ')}.`}</p> : null}
    </>
  );
}
