import type { OpenSpec } from '../shared/api';
import { PENDENCY_ORDER, pendencyText, specPendency, type PendencyKind } from '../shared/attention';

export interface ActiveSpec {
  id: string;
  title: string;
  href: string;
  urgency: PendencyKind;
  pending: string;
}

/** Máximo de specs na lista "Em andamento" da barra lateral. */
export const ACTIVE_LIMIT = 5;

const INACTIVE_STATUSES = ['draft', 'implemented', 'cancelled'];

function isActive(spec: OpenSpec): boolean {
  return !INACTIVE_STATUSES.includes(spec.meta.status) && !spec.meta.cancelled_at;
}

function activeSpec(spec: OpenSpec): ActiveSpec {
  const found = specPendency(spec);
  const { id, title } = spec.meta;
  return { id, title, href: `/specs/${id}`, urgency: found?.kind ?? 'agent', pending: found?.text ?? pendencyText('agent', 0) };
}

/** Specs em andamento (sem rascunho, concluída nem cancelada), da mais urgente à menos; no empate, a mais recente. */
export function activeSpecs(specs: readonly OpenSpec[]): ActiveSpec[] {
  const updated = new Map(specs.map((spec) => [spec.meta.id, spec.meta.updated_at ?? '']));
  const recent = (a: ActiveSpec, b: ActiveSpec) => (updated.get(b.id) ?? '').localeCompare(updated.get(a.id) ?? '') || b.id.localeCompare(a.id);
  return specs
    .filter(isActive)
    .map(activeSpec)
    .sort((a, b) => PENDENCY_ORDER.indexOf(a.urgency) - PENDENCY_ORDER.indexOf(b.urgency) || recent(a, b));
}
