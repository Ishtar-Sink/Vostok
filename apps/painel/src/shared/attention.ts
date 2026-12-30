import type { OpenSpec, TaskSummary } from './api';
import { isClosedTask } from './status';

/** Tarefa que falta concluir, com a spec dela. */
export interface RemainingTask extends TaskSummary {
  spec: string;
}

const waveOrder = (wave: string) => (wave === '' ? Number.POSITIVE_INFINITY : Number(wave));

/** As tarefas não fechadas de cada spec, na ordem das specs, por onda (as sem onda por último) e por ID. */
export function remainingTasks(specs: OpenSpec[]): RemainingTask[] {
  return specs.flatMap((spec) =>
    spec.tasks
      .filter((task) => !isClosedTask(task.status))
      .map((task) => ({ ...task, spec: spec.meta.id }))
      .sort((a, b) => waveOrder(a.wave) - waveOrder(b.wave) || a.id.localeCompare(b.id)),
  );
}

export type PendencyKind = 'blocked' | 'review' | 'approval' | 'running' | 'agent';

export interface Pendency {
  kind: PendencyKind;
  count: number;
  text: string;
}

/** Da mais urgente para a menos urgente: bloqueada, a conferir, a aprovar, em execução, aguarda o agente. */
export const PENDENCY_ORDER: readonly PendencyKind[] = ['blocked', 'review', 'approval', 'running', 'agent'];

/** Antes do início não há o que conferir: o teste manual só aceita o resultado de antes. */
export const BEFORE_START_STATUSES = ['pending', 'approved', 'queued'];
const RUNNING_STATUSES = ['queued', 'in_progress', 'validating'];
const APPROVAL_STATUSES = ['pending', 'executed'];
const SPEC_APPROVAL_STATUSES = ['refined', 'implemented'];
const WAITING_AGENT_TEXT = 'aguarda o agente';

/** A aprovação e a finalização são pedidas no chat: a página do item não tem botão para elas. */
export const CHAT_ACTION_NOTE = 'Ação feita no chat do agente.';

const plural = (count: number, one: string, many: string) => (count === 1 ? one : many);

/** As palavras da pendência, as mesmas no Início, na barra lateral, no Trabalho e na página do item (RF-33). */
export function pendencyText(kind: PendencyKind, count: number): string {
  switch (kind) {
    case 'blocked':
      return `${count} ${plural(count, 'bloqueada', 'bloqueadas')}`;
    case 'review':
      return `${count} a conferir`;
    case 'approval':
      return `${count} ${plural(count, 'aprovação', 'aprovações')}`;
    case 'running':
      return `${count} em execução`;
    case 'agent':
      return WAITING_AGENT_TEXT;
  }
}

const pendency = (kind: PendencyKind, count: number): Pendency => ({ kind, count, text: pendencyText(kind, count) });

/** O que a pendência da tarefa lê dela: o status e a conferência das evidências. */
export type PendencySource = Pick<TaskSummary, 'status' | 'evidence_counts' | 'pending_reviews'>;

/** Evidências a conferir da tarefa; a CLI anterior à SPEC-117 só mandava `pending_reviews`. */
export function reviewsOf(task: PendencySource): number {
  if (BEFORE_START_STATUSES.includes(task.status)) return 0;
  return task.evidence_counts?.a_conferir ?? task.pending_reviews ?? 0;
}

/** Testes manuais bloqueados que param a tarefa: só valem sem evidência a conferir. */
export function blockedTests(task: PendencySource): number {
  if (task.status !== 'awaiting_review' || reviewsOf(task) > 0) return 0;
  return task.evidence_counts?.bloqueadas ?? 0;
}

export function blockedTestsText(count: number): string {
  return `${count} ${plural(count, 'teste manual bloqueado', 'testes manuais bloqueados')}`;
}

function taskKind(task: PendencySource): PendencyKind | null {
  if (task.status === 'blocked' || blockedTests(task) > 0) return 'blocked';
  if (task.status === 'awaiting_review') return reviewsOf(task) > 0 ? 'review' : 'agent';
  if (APPROVAL_STATUSES.includes(task.status)) return 'approval';
  if (RUNNING_STATUSES.includes(task.status)) return 'running';
  return null;
}

const taskCount = (task: PendencySource, kind: PendencyKind) => (kind === 'review' ? reviewsOf(task) : 1);

/** A pendência da tarefa; `null` quando nada espera ninguém (aprovada, concluída, cancelada). */
export function taskPendency(task: PendencySource): Pendency | null {
  const kind = taskKind(task);
  return kind ? pendency(kind, taskCount(task, kind)) : null;
}

function specApprovals(spec: OpenSpec): number {
  const { status } = spec.meta;
  return SPEC_APPROVAL_STATUSES.includes(status) || (status === 'approved' && spec.plan) ? 1 : 0;
}

/** A pendência mais urgente da spec, com a quantidade dela; `a conferir` soma as evidências das tarefas. */
export function specPendency(spec: OpenSpec): Pendency | null {
  const counts: Record<PendencyKind, number> = { blocked: 0, review: 0, approval: specApprovals(spec), running: 0, agent: 0 };
  for (const task of spec.tasks) {
    const kind = taskKind(task);
    if (kind) counts[kind] += taskCount(task, kind);
  }
  const kind = PENDENCY_ORDER.find((candidate) => counts[candidate] > 0);
  return kind ? pendency(kind, counts[kind]) : null;
}

/** Cor de um texto de ação ou de pendência: vermelho, roxo ou apagado (RF-33, RF-49, RF-62). */
export type ActionTone = 'danger' | 'primary' | 'muted';

export type TaskActionKind = 'unblock' | 'review' | 'approve' | 'finalize' | 'agent' | 'none';

/** A ação da tarefa na coluna Pendência da aba Tarefas e no cartão do Quadro. */
export interface TaskAction {
  kind: TaskActionKind;
  /** Quantidade que o texto cita: as evidências a conferir em `review`; 0 nas demais. */
  count: number;
  /** Texto da tabela: o verbo da ação, "aguarda o agente" ou um traço. */
  text: string;
  /** Texto do cartão: o mesmo da tabela, ou `null` quando nada espera o usuário (`agent` e `none`). */
  cardText: string | null;
  tone: ActionTone;
}

const NO_ACTION_TEXT = '—';

const PENDENCY_TONES: Record<PendencyKind, ActionTone> = { blocked: 'danger', review: 'primary', approval: 'primary', running: 'muted', agent: 'muted' };

/** A cor da pendência de uma spec: vermelha no bloqueio, roxa no que espera o usuário, apagada no resto. */
export function pendencyTone(kind: PendencyKind | null): ActionTone {
  return kind ? PENDENCY_TONES[kind] : 'muted';
}

const action = (kind: TaskActionKind, text: string, tone: ActionTone, count = 0): TaskAction => ({
  kind,
  count,
  text,
  cardText: tone === 'muted' ? null : text,
  tone,
});

/** A ação da tarefa, pela tabela "Ação da tarefa" da SPEC-117; as palavras da pendência em `taskPendency` não mudam. */
export function taskAction(task: PendencySource): TaskAction {
  if (task.status === 'blocked' || blockedTests(task) > 0) return action('unblock', 'Destravar', 'danger');
  if (task.status === 'awaiting_review') {
    const reviews = reviewsOf(task);
    if (reviews === 0) return action('agent', WAITING_AGENT_TEXT, 'muted');
    return action('review', `Conferir ${String(reviews)} ${plural(reviews, 'evidência', 'evidências')}`, 'primary', reviews);
  }
  if (task.status === 'pending') return action('approve', 'Aprovar tarefa', 'primary');
  if (task.status === 'executed') return action('finalize', 'Finalizar tarefa', 'primary');
  return action('none', NO_ACTION_TEXT, 'muted');
}
