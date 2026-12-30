import type { ReviewStatus } from '../../../shared/api';
import type { BadgeTone } from '../../../ui/badge/badge';
import type { EvidenceEntry } from '../evidence-list/evidence-items';

export interface StatusBadge {
  label: string;
  tone: BadgeTone;
}

const NO_REVIEW: StatusBadge = { label: 'Sem aval', tone: 'neutral' };

const BADGES: Record<ReviewStatus, StatusBadge> = {
  'a conferir': { label: 'A conferir', tone: 'warning' },
  'falta testar': { label: 'Falta testar', tone: 'warning' },
  bloqueada: { label: 'Bloqueada', tone: 'neutral' },
  recusada: { label: 'Recusada', tone: 'danger' },
  conferida: { label: 'Conferida', tone: 'success' },
  'não gerada': { label: 'Não gerada', tone: 'neutral' },
  'sem aval': NO_REVIEW,
};

/** Selo do estado da evidência, o mesmo na lista e no visor. */
export function statusBadge({ review }: EvidenceEntry): StatusBadge {
  return (review && BADGES[review.status]) || NO_REVIEW;
}
