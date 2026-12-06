import type { ProjectStatusCount } from '../../shared/api';
import { statusLabel, statusTone } from '../../shared/status';
import type { BadgeTone } from '../../ui/badge/badge';

const PROJECT_STATUS: Record<string, { label: string; tone: BadgeTone }> = {
  draft: { label: 'rascunho', tone: 'neutral' },
  proposed: { label: 'proposto', tone: 'info' },
  approved: { label: 'aprovado', tone: 'primary' },
  clear: { label: 'liberado', tone: 'success' },
  closed: { label: 'fechado', tone: 'accent' },
  archived: { label: 'arquivado', tone: 'neutral' },
};

export const projectStatusLabel = (status: string): string => PROJECT_STATUS[status]?.label ?? statusLabel(status);
export const projectStatusTone = (status: string): BadgeTone => PROJECT_STATUS[status]?.tone ?? statusTone(status);

export function byStatusText(counts: ProjectStatusCount[]): string {
  if (counts.length === 0) return '—';
  return counts.map((item) => `${item.count} ${statusLabel(item.status)}`).join(' · ');
}
