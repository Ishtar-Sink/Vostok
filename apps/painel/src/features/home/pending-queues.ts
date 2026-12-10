import type { OpenSpec, TaskSummary } from '../../shared/api';
import { taskLevel, type LevelId } from '../../shared/work-item/level-chip';

export type Verb = 'approve' | 'review' | 'unblock' | 'run';
export type GroupId = 'attention' | 'approvals' | 'running';

export interface WaitingItem {
  key: string;
  verb: Verb;
  action: string;
  level: LevelId;
  itemId: string;
  title: string;
  href: string;
  since?: string;
}

export interface HomeGroup {
  id: GroupId;
  label: string;
  items: WaitingItem[];
}

const RUNNING_STATUSES = ['queued', 'in_progress', 'validating'];

function specItem(spec: OpenSpec, action: string, href: string, since?: string): WaitingItem {
  const id = spec.meta.id;
  return { key: `${id}:${action}`, verb: 'approve', action, level: 'spec', itemId: id, title: spec.meta.title, href, since };
}

function taskItem(spec: OpenSpec, task: TaskSummary, verb: Verb, action: string): WaitingItem {
  return {
    key: `${spec.meta.id}/${task.id}:${action}`,
    verb,
    action,
    level: taskLevel(task.type),
    itemId: `${spec.meta.id} · ${task.id}`,
    title: task.title,
    href: `/tarefas/${spec.meta.id}/${task.id}`,
  };
}

/** Só há o que conferir quando alguma evidência já foi gerada e ainda não foi conferida. */
function hasReviews(task: TaskSummary): boolean {
  return (task.pending_reviews ?? 0) > 0;
}

function evidenceAction(task: TaskSummary): string {
  const pending = task.pending_reviews ?? 0;
  return pending === 1 ? 'Conferir 1 evidência' : `Conferir ${String(pending)} evidências`;
}

function unblockAction(task: TaskSummary): string {
  return task.waiting_reason ? `Destravar: ${task.waiting_reason}` : 'Destravar a tarefa';
}

function planAction(spec: OpenSpec): string {
  return spec.plan_outdated ? 'Aprovar o plano desatualizado' : 'Aprovar o plano';
}

function tasksWhere(
  specs: OpenSpec[],
  status: string,
  verb: Verb,
  action: (task: TaskSummary) => string,
  accepts: (task: TaskSummary) => boolean = () => true,
): WaitingItem[] {
  return specs.flatMap((spec) =>
    spec.tasks.filter((task) => task.status === status && accepts(task)).map((task) => taskItem(spec, task, verb, action(task))),
  );
}

/** Só entra o que o agente não faz sozinho: decisões e conferências do usuário. */
export function waitingItems(specs: OpenSpec[]): WaitingItem[] {
  const refined = specs.filter((spec) => spec.meta.status === 'refined');
  const planned = specs.filter((spec) => spec.plan && spec.meta.status === 'approved');
  const implemented = specs.filter((spec) => spec.meta.status === 'implemented');
  return [
    ...refined.map((spec) => specItem(spec, 'Aprovar a spec', `/specs/${spec.meta.id}`, spec.meta.refined_at)),
    ...planned.map((spec) => specItem(spec, planAction(spec), `/specs/${spec.meta.id}/plano`)),
    ...tasksWhere(specs, 'pending', 'approve', () => 'Aprovar a tarefa'),
    ...tasksWhere(specs, 'executed', 'approve', () => 'Finalizar a tarefa'),
    ...implemented.map((spec) => specItem(spec, 'Finalizar a spec', `/specs/${spec.meta.id}`, spec.meta.updated_at)),
    ...tasksWhere(specs, 'awaiting_review', 'review', evidenceAction, hasReviews),
    ...tasksWhere(specs, 'blocked', 'unblock', unblockAction),
  ];
}

/** As tarefas que o agente executa agora e as que esperam ele gerar as evidências: não pedem nada ao usuário. */
export function runningItems(specs: OpenSpec[]): WaitingItem[] {
  return [
    ...RUNNING_STATUSES.flatMap((status) => tasksWhere(specs, status, 'run', () => 'Em execução')),
    ...tasksWhere(specs, 'awaiting_review', 'run', () => 'Aguarda o agente', (task) => !hasReviews(task)),
  ];
}

/** Ordem das aprovações: finalizar spec, finalizar tarefas, aprovar plano, aprovar spec e aprovar tarefas. */
function approvalRank(item: WaitingItem): number {
  if (item.action === 'Finalizar a spec') return 0;
  if (item.action === 'Finalizar a tarefa') return 1;
  if (item.action.startsWith('Aprovar o plano')) return 2;
  return item.action === 'Aprovar a spec' ? 3 : 4;
}

/** Os três grupos do Início, sempre na mesma ordem, mesmo vazios. */
export function homeGroups(specs: OpenSpec[]): HomeGroup[] {
  const items = waitingItems(specs);
  const blocked = items.filter((item) => item.verb === 'unblock');
  const reviews = items.filter((item) => item.verb === 'review');
  const approvals = items.filter((item) => item.verb === 'approve').sort((a, b) => approvalRank(a) - approvalRank(b));
  return [
    { id: 'attention', label: 'Bloqueios e conferências', items: [...blocked, ...reviews] },
    { id: 'approvals', label: 'Aprovações', items: approvals },
    { id: 'running', label: 'Em execução', items: runningItems(specs) },
  ];
}
