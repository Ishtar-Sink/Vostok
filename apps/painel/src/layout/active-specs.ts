import type { OpenSpec } from '../shared/api';

export type Urgency = 'blocked' | 'review' | 'approve' | 'running' | 'idle';

export interface ActiveSpec {
  id: string;
  title: string;
  href: string;
  urgency: Urgency;
  pending: string;
}

/** Máximo de specs na lista "Em andamento" da barra lateral. */
export const ACTIVE_LIMIT = 5;

const URGENCY_ORDER: readonly Urgency[] = ['blocked', 'review', 'approve', 'running', 'idle'];
const INACTIVE_STATUSES = ['draft', 'implemented', 'cancelled'];
const RUNNING_STATUSES = ['queued', 'in_progress', 'validating'];
const APPROVAL_STATUSES = ['pending', 'executed'];

function isActive(spec: OpenSpec): boolean {
  return !INACTIVE_STATUSES.includes(spec.meta.status) && !spec.meta.cancelled_at;
}

function counts(spec: OpenSpec): Record<Exclude<Urgency, 'idle'>, number> {
  const { tasks, meta } = spec;
  const ownApproval = meta.status === 'refined' || (meta.status === 'approved' && spec.plan) ? 1 : 0;
  return {
    blocked: tasks.filter((task) => task.status === 'blocked').length,
    review: tasks.filter((task) => task.status === 'awaiting_review' && (task.pending_reviews ?? 0) > 0).length,
    approve: ownApproval + tasks.filter((task) => APPROVAL_STATUSES.includes(task.status)).length,
    running: tasks.filter((task) => RUNNING_STATUSES.includes(task.status)).length,
  };
}

function pendingLabel(urgency: Urgency, count: number): string {
  const total = String(count);
  if (urgency === 'blocked') return `${total} bloqueada`;
  if (urgency === 'review') return `${total} a conferir`;
  if (urgency === 'approve') return count === 1 ? '1 aprovação' : `${total} aprovações`;
  if (urgency === 'running') return `${total} em execução`;
  return 'aguarda o agente';
}

function activeSpec(spec: OpenSpec): ActiveSpec {
  const byUrgency = counts(spec);
  const urgency = URGENCY_ORDER.find((item) => item !== 'idle' && byUrgency[item] > 0) ?? 'idle';
  const count = urgency === 'idle' ? 0 : byUrgency[urgency];
  const { id, title } = spec.meta;
  return { id, title, href: `/specs/${id}`, urgency, pending: pendingLabel(urgency, count) };
}

/** Specs em andamento (sem rascunho, concluída nem cancelada), da mais urgente à menos; no empate, a mais recente. */
export function activeSpecs(specs: readonly OpenSpec[]): ActiveSpec[] {
  const updated = new Map(specs.map((spec) => [spec.meta.id, spec.meta.updated_at ?? '']));
  const recent = (a: ActiveSpec, b: ActiveSpec) => (updated.get(b.id) ?? '').localeCompare(updated.get(a.id) ?? '') || b.id.localeCompare(a.id);
  return specs
    .filter(isActive)
    .map(activeSpec)
    .sort((a, b) => URGENCY_ORDER.indexOf(a.urgency) - URGENCY_ORDER.indexOf(b.urgency) || recent(a, b));
}
