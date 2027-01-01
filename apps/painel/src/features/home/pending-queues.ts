import type { OpenSpec, TaskSummary } from '../../shared/api';
import { blockedTests, blockedTestsText, reviewsOf } from '../../shared/attention';
import type { ConferenceQueue } from '../../shared/review-queue-api';
import { conferenceHref, taskLabel } from '../../shared/work-address';
import type { LevelId } from '../../shared/work-item/level-chip';
import { plural } from '../conference/conference-queue';
import { questionHref } from '../questions/questions-order';
import type { QuestionScope } from '../questions/questions-scopes';
import { ACCEPT_STORY, storyItems } from './story-queue';

export type Verb = 'approve' | 'review' | 'unblock' | 'run' | 'look';
export type GroupId = 'attention' | 'approvals' | 'running' | 'later';

export interface WaitingItem {
  key: string;
  verb: Verb;
  action: string;
  level: LevelId;
  itemId: string;
  title: string;
  href: string;
  since?: string;
  /** Texto da linha que agrupa tarefas, como `2 tarefas`. */
  quantity?: string;
  /** Evidências a conferir da linha de conferência. */
  evidences?: number;
  /** Perguntas em aberto da linha "Responder". */
  questions?: number;
  /** Motivo do bloqueio, cortado na linha do Início. */
  note?: string;
}

export interface HomeGroup {
  id: GroupId;
  label: string;
  items: WaitingItem[];
}

const PROJECT_PREFIX = 'PRJ-';

const RUNNING_STATUSES = ['queued', 'in_progress', 'validating'];

function specItem(spec: OpenSpec, action: string, href: string, since?: string): WaitingItem {
  const id = spec.meta.id;
  return { key: `${id}:${action}`, verb: 'approve', action, level: 'spec', itemId: id, title: spec.meta.title, href, since };
}

function unblockNote(task: TaskSummary): string | undefined {
  const blocked = blockedTests(task);
  return blocked > 0 ? blockedTestsText(blocked) : task.waiting_reason || undefined;
}

function taskItem(spec: OpenSpec, task: TaskSummary, verb: Verb, action: string): WaitingItem {
  return {
    key: `${spec.meta.id}/${task.id}:${action}`,
    verb,
    action,
    level: 'task',
    itemId: `${spec.meta.id} · ${task.id}`,
    title: task.title,
    href: verb === 'review' ? conferenceHref({ spec: spec.meta.id, task: task.id }) : `/tarefas/${spec.meta.id}/${task.id}`,
    evidences: verb === 'review' ? reviewsOf(task) : undefined,
    since: task.status_since || undefined,
    note: verb === 'unblock' ? unblockNote(task) : undefined,
  };
}

/** Só há o que conferir quando alguma evidência já foi gerada e ainda não foi conferida. */
function hasReviews(task: TaskSummary): boolean {
  return reviewsOf(task) > 0;
}

const hasBlockedTest = (task: TaskSummary) => blockedTests(task) > 0;

const evidenceAction = (): string => 'Conferir';

const unblockAction = (): string => 'Destravar';

function planAction(spec: OpenSpec): string {
  return spec.plan_outdated ? 'Aprovar plano desatualizado' : 'Aprovar plano';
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
    ...refined.map((spec) => specItem(spec, 'Aprovar spec', `/specs/${spec.meta.id}`, spec.meta.refined_at)),
    ...planned.map((spec) => specItem(spec, planAction(spec), `/specs/${spec.meta.id}/plano`)),
    ...tasksWhere(specs, 'pending', 'approve', () => 'Aprovar tarefa'),
    ...tasksWhere(specs, 'executed', 'approve', () => 'Finalizar tarefa'),
    ...implemented.map((spec) => specItem(spec, 'Finalizar spec', `/specs/${spec.meta.id}`, spec.meta.updated_at)),
    ...storyItems(specs),
    ...tasksWhere(specs, 'awaiting_review', 'review', evidenceAction, hasReviews),
    ...tasksWhere(specs, 'blocked', 'unblock', unblockAction),
    ...tasksWhere(specs, 'awaiting_review', 'unblock', unblockAction, hasBlockedTest),
  ];
}

const tasksLabel = (count: number) => (count === 1 ? '1 tarefa' : `${String(count)} tarefas`);

function specRow(spec: OpenSpec, action: string, count: number, verb: Verb): WaitingItem {
  const id = spec.meta.id;
  return { key: `${id}:${action}`, verb, action, level: 'spec', itemId: id, title: spec.meta.title, href: `/specs/${id}`, quantity: tasksLabel(count) };
}

/** Tarefas da mesma spec com o mesmo status viram uma linha da spec, mesmo quando é uma só. */
function groupedTasks(specs: OpenSpec[], status: string, action: string): WaitingItem[] {
  return specs.flatMap((spec) => {
    const count = spec.tasks.filter((task) => task.status === status).length;
    return count === 0 ? [] : [specRow(spec, action, count, 'approve')];
  });
}

/** Uma linha por spec com tarefas que o agente executa ou que esperam ele gerar as evidências: não pedem nada ao usuário. */
export function runningItems(specs: OpenSpec[]): WaitingItem[] {
  return specs.flatMap((spec) => {
    const running = spec.tasks.filter((task) => RUNNING_STATUSES.includes(task.status));
    const waiting = spec.tasks.filter((task) => task.status === 'awaiting_review' && !hasReviews(task) && !hasBlockedTest(task));
    if (running.length + waiting.length === 0) return [];
    const action = running.length > 0 ? 'Em execução' : 'Aguarda o agente';
    return [{ ...specRow(spec, action, running.length + waiting.length, 'run'), key: `${spec.meta.id}:running` }];
  });
}

/** Uma linha "Responder" por escopo com perguntas em aberto. */
export function questionItems(scopes: QuestionScope[]): WaitingItem[] {
  return scopes
    .filter((scope) => scope.abertas > 0)
    .map((scope) => ({
      key: `${scope.escopo}:responder`,
      verb: 'approve',
      action: 'Responder',
      level: scope.escopo.startsWith(PROJECT_PREFIX) ? 'project' : 'spec',
      itemId: scope.escopo,
      title: scope.titulo,
      href: questionHref(scope.escopo),
      questions: scope.abertas,
    }));
}

/** Ordem das aprovações: finalizar spec, aceitar história, que libera as seguintes, finalizar tarefas, aprovar plano, aprovar spec e aprovar tarefas. */
function approvalRank(item: WaitingItem): number {
  // o refinamento vem antes de aprovar a spec
  if (item.action === 'Responder') return -1;
  if (item.action === 'Finalizar spec') return 0;
  if (item.action === ACCEPT_STORY) return 0.5;
  if (item.action.startsWith('Finalizar')) return 1;
  if (item.action.startsWith('Aprovar plano')) return 2;
  return item.action === 'Aprovar spec' ? 3 : 4;
}

/** Os três grupos do Início, sempre na mesma ordem, mesmo vazios. */
export function homeGroups(specs: OpenSpec[], scopes: QuestionScope[] = []): HomeGroup[] {
  const items = waitingItems(specs);
  const blocked = items.filter((item) => item.verb === 'unblock');
  const reviews = items.filter((item) => item.verb === 'review');
  const approvals = [
    ...items.filter((item) => item.verb === 'approve' && (item.level === 'spec' || item.level === 'story')),
    ...questionItems(scopes),
    ...groupedTasks(specs, 'executed', 'Finalizar tarefas'),
    ...groupedTasks(specs, 'pending', 'Aprovar tarefas'),
  ].sort((a, b) => approvalRank(a) - approvalRank(b));
  return [
    { id: 'attention', label: 'Bloqueios e conferências', items: [...blocked, ...reviews] },
    { id: 'approvals', label: 'Aprovações', items: approvals },
    { id: 'running', label: 'Em execução', items: runningItems(specs) },
  ];
}

/** Uma linha por tarefa com print para olhar depois; não é pendência e fica fora de `homeGroups`. */
export function laterGroup(queue: ConferenceQueue): HomeGroup {
  const items: WaitingItem[] = (queue.tasks ?? []).map((task) => ({
    key: `${task.spec}/${task.task}:olhar`,
    verb: 'look',
    action: 'Olhar depois',
    level: 'task',
    itemId: taskLabel(task.spec, task.task),
    title: task.task_title,
    href: conferenceHref({ later: true, spec: task.spec, task: task.task }),
    quantity: plural(task.evidences.length, 'print', 'prints'),
  }));
  return { id: 'later', label: 'Para olhar depois', items };
}
