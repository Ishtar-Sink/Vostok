import type { SubtaskCount } from '../../shared/api';
import { statusLabel, statusTone } from '../../shared/status';
import { subtaskHref } from '../../shared/work-address';
import type { Work, WorkRow } from './work-rows';

export const hasSubtasks = (count?: SubtaskCount): boolean => (count?.items?.length ?? 0) > 0;

function subtaskRows(task: WorkRow): WorkRow[] {
  return (task.subtasks?.items ?? []).map((item) => ({
    key: `${task.key}/${item.id}`,
    level: 'subtask',
    id: item.id,
    title: item.title,
    detail: [],
    status: item.status,
    statusLabel: statusLabel(item.status),
    tone: statusTone(item.status),
    parent: task.id,
    done: item.status === 'done' ? 1 : 0,
    total: 1,
    // A avulsa não tem spec: o endereço dela parte do próprio ID.
    href: subtaskHref(task.parent ?? task.id, task.id, item.id),
    depth: task.depth + 1,
    hasChildren: false,
    archived: task.archived,
    pendency: '',
    wave: '',
    persona: '',
  }));
}

/** Filhas de uma linha da Árvore: as da tarefa saem do resumo dela; as das demais, do trabalho. */
export const childRows = (work: Work, row: WorkRow): WorkRow[] => (row.level === 'task' ? subtaskRows(row) : work.childrenOf(row.key));
