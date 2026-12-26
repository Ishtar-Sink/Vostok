import type { QuickTask } from '../../shared/api-quick';
import { taskPendency } from '../../shared/attention';
import type { WorkParams } from '../../shared/work-address';
import { hits, plain, QUICK_KEY, taskRow, waitsForUser, type Work, type WorkRow } from './work-rows';

export const QUICK_TITLE = 'Tarefas avulsas';

const CLOSED = ['promoted', 'cancelled'];

function inState(quick: QuickTask, state: WorkParams['state']): boolean {
  switch (state) {
    case 'andamento':
      return !quick.archived && !CLOSED.includes(quick.status);
    case 'rascunhos':
      return false;
    case 'arquivadas':
      return quick.archived;
    case 'todas':
      return true;
  }
}

/** Como nas specs, a busca vale em todos os estados. */
function isShown(quick: QuickTask, params: WorkParams): boolean {
  const query = plain(params.search.trim());
  const found = query === '' ? inState(quick, params.state) : hits(query, quick.id, quick.title);
  return found && (!params.pending || waitsForUser(taskPendency({ ...quick.progress, status: quick.status })));
}

function quickRow(quick: QuickTask): WorkRow {
  const { id, title, status } = quick;
  return { ...taskRow(id, { ...quick.progress, id, title, status }, 0, quick.archived), key: id, parent: null, href: `/tarefas/${id}` };
}

const groupRow = (total: number): WorkRow => ({
  key: QUICK_KEY,
  level: 'project',
  group: true,
  id: QUICK_KEY,
  title: QUICK_TITLE,
  detail: [],
  status: '',
  statusLabel: '',
  tone: 'neutral',
  parent: null,
  done: 0,
  total,
  href: '',
  depth: 0,
  hasChildren: true,
  archived: false,
  pendency: '',
  wave: '',
  persona: '',
});

/** Acrescenta ao trabalho as avulsas que passam nos filtros: um grupo no fim da Árvore e, em `quick`, as linhas da Lista e do Quadro. */
export function withQuick(work: Work, quick: QuickTask[] | undefined, params: WorkParams): Work {
  const rows = (quick ?? []).filter((item) => isShown(item, params)).map(quickRow);
  if (rows.length === 0) return work;
  return {
    ...work,
    quick: rows,
    tasks: work.tasks + rows.length,
    roots: [...work.roots, groupRow(rows.length)],
    childrenOf: (key) => (key === QUICK_KEY ? rows.map((row) => ({ ...row, depth: 1 })) : work.childrenOf(key)),
  };
}
