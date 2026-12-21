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

export type ProjectPhase = 'running' | 'paused' | 'other';

export interface ProjectFacts { status: string; paused_at?: string; paused_reason?: string }

export interface ProjectBadge { status: string; label: string; tone: BadgeTone }

const IN_PROGRESS_STATUSES = ['approved', 'clear'];

const PHASE_BADGES: Record<'running' | 'paused', ProjectBadge> = {
  running: { status: 'project_running', label: 'em andamento', tone: 'info' },
  paused: { status: 'project_paused', label: 'pausado', tone: 'warning' },
};

/** Em andamento e pausado valem só para a decomposição aprovada; fechado e arquivado seguem o status, com a pausa gravada ou não (RN-01, CB-07). */
export function projectPhase({ status, paused_at }: ProjectFacts): ProjectPhase {
  if (!IN_PROGRESS_STATUSES.includes(status)) return 'other';
  return paused_at ? 'paused' : 'running';
}

export function projectBadge(project: ProjectFacts): ProjectBadge {
  const phase = projectPhase(project);
  if (phase !== 'other') return PHASE_BADGES[phase];
  return { status: project.status, label: projectStatusLabel(project.status), tone: projectStatusTone(project.status) };
}

const DONE_SPEC_STATUSES = ['implemented', 'archived'];

/** Spec pronta, na conta do projeto e da onda: a implementada ou a arquivada; a cancelada fica fora da conta (RN-02). */
export const isSpecDone = (status: string): boolean => DONE_SPEC_STATUSES.includes(status);

/** Specs prontas do projeto, somadas da contagem por status que a API traz sem as canceladas (RF-07). */
export const specsDone = (counts: ProjectStatusCount[]): number =>
  counts.filter((item) => isSpecDone(item.status)).reduce((sum, item) => sum + item.count, 0);

export function byStatusText(counts: ProjectStatusCount[]): string {
  if (counts.length === 0) return '—';
  return counts.map((item) => `${item.count} ${statusLabel(item.status)}`).join(' · ');
}
