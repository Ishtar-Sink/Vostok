import type { ConferenceQueue, ConferenceTask, MachineVerdict } from '../../shared/review-queue-api';
import type { ConferenceEntry } from '../../shared/work-address';
import type { ProgressSegment } from '../../ui/segmented-progress/segmented-progress.types';

export type Decision = 'aceita' | 'recusada' | 'bloqueada';

export interface QueueItem {
  spec: string;
  task: string;
  id: string;
}

/** A fila de uma visita a `/conferir`: as tarefas já giradas pela entrada e as evidências em ordem. */
export interface Session {
  tasks: ConferenceTask[];
  items: QueueItem[];
  start: number;
}

export function itemKey(item: QueueItem): string {
  return `${item.spec}/${item.task}/${item.id}`;
}

export function sameTask(a: QueueItem, b: { spec: string; task: string }): boolean {
  return a.spec === b.spec && a.task === b.task;
}

export function sessionOf(queue: ConferenceQueue, entry: ConferenceEntry): Session {
  const found = queue.tasks.findIndex((task) => task.spec === entry.spec && (!entry.task || task.task === entry.task));
  const first = Math.max(found, 0);
  const tasks = [...queue.tasks.slice(first), ...queue.tasks.slice(0, first)];
  const items = tasks.flatMap((task) => task.evidences.map((evidence) => ({ spec: task.spec, task: task.task, id: evidence.id })));
  const inEntry = (item: QueueItem) => item.spec === entry.spec && item.task === entry.task && item.id === entry.evidence;
  const start = found >= 0 && entry.task && entry.evidence ? Math.max(items.findIndex(inEntry), 0) : 0;
  return { tasks, items, start };
}

export function verdictOf(session: Session, item: QueueItem): MachineVerdict | null {
  const task = session.tasks.find((candidate) => sameTask(item, candidate));
  return task?.evidences.find((evidence) => evidence.id === item.id)?.verdict ?? null;
}

export function positionText(items: QueueItem[], index: number): string {
  const item = items[index];
  const ofTask = items.filter((candidate) => sameTask(candidate, item));
  const inTask = ofTask.indexOf(item) + 1;
  return `${index + 1} de ${items.length} · ${item.task}: ${inTask} de ${ofTask.length}`;
}

export function decidedText(decisions: ReadonlyMap<string, Decision>, total: number): string {
  return `${decisions.size} de ${total} decididas`;
}

type KeySet = Pick<ReadonlySet<string>, 'has'>;

/** As chaves que a fila não oferece mais: as decididas e as puladas. */
export function settledKeys(decisions: ReadonlyMap<string, Decision>, skipped: ReadonlySet<string>): ReadonlySet<string> {
  return new Set([...decisions.keys(), ...skipped]);
}

export function nextUndecided(items: QueueItem[], index: number, settled: KeySet): number | null {
  for (let step = 1; step < items.length; step += 1) {
    const candidate = (index + step) % items.length;
    if (!settled.has(itemKey(items[candidate]))) return candidate;
  }
  return null;
}

export function skipToEnd(
  items: QueueItem[],
  index: number,
  settled: KeySet,
): { items: QueueItem[]; index: number } | null {
  const moved = [...items.slice(0, index), ...items.slice(index + 1), items[index]];
  for (let step = 0; step < items.length - 1; step += 1) {
    const candidate = (index + step) % (items.length - 1);
    if (!settled.has(itemKey(moved[candidate]))) return { items: moved, index: candidate };
  }
  return null;
}

export function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

export interface ResultCounts {
  accepted: number;
  rejected: number;
  blocked: number;
  skipped: number;
}

/** A pulada que depois foi decidida conta só como decidida. */
export function resultCounts(items: QueueItem[], decisions: ReadonlyMap<string, Decision>, skipped: ReadonlySet<string>): ResultCounts {
  const results = items.map((item) => decisions.get(itemKey(item)));
  return {
    accepted: results.filter((result) => result === 'aceita').length,
    rejected: results.filter((result) => result === 'recusada').length,
    blocked: results.filter((result) => result === 'bloqueada').length,
    skipped: items.filter((item) => skipped.has(itemKey(item)) && !decisions.has(itemKey(item))).length,
  };
}

export function resultParts({ accepted, rejected, blocked, skipped }: ResultCounts): string[] {
  return [
    accepted > 0 ? plural(accepted, 'aceita', 'aceitas') : '',
    rejected > 0 ? plural(rejected, 'recusada', 'recusadas') : '',
    blocked > 0 ? plural(blocked, 'bloqueada', 'bloqueadas') : '',
    skipped > 0 ? plural(skipped, 'pulada', 'puladas') : '',
  ].filter(Boolean);
}

export function handoffText(
  session: Session,
  decisions: ReadonlyMap<string, Decision>,
  from: QueueItem,
  to: QueueItem,
  skipped: ReadonlySet<string> = new Set(),
): string {
  const ofTask = session.items.filter((item) => sameTask(item, from));
  const parts = resultParts(resultCounts(ofTask, decisions, skipped));
  const title = session.tasks.find((task) => task.spec === to.spec && task.task === to.task)?.task_title ?? '';
  return `${from.task}: ${parts.join(', ')}. Próxima: ${to.task} · ${title}`;
}

export function taskSegments(session: Session, decisions: ReadonlyMap<string, Decision>, current: QueueItem): ProgressSegment[] {
  return session.tasks.map((task) => {
    const done = task.evidences.every((evidence) => decisions.has(itemKey({ spec: task.spec, task: task.task, id: evidence.id })));
    const tone = done ? 'success' : sameTask(current, task) ? 'primary' : 'neutral';
    return { id: `${task.spec}/${task.task}`, label: task.task, value: task.evidences.length, tone };
  });
}
