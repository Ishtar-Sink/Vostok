import type { BadgeTone } from '../ui/badge/badge';
import type { StorySituation, StoryState } from './story-api';

const TONES: Record<string, BadgeTone> = {
  draft: 'neutral',
  refined: 'info',
  approved: 'primary',
  planned: 'accent',
  implemented: 'success',
  archived: 'neutral',
  cancelled: 'danger',
  promoted: 'neutral',
  pending: 'neutral',
  queued: 'neutral',
  in_progress: 'info',
  awaiting_review: 'warning',
  executed: 'success',
  validating: 'info',
  blocked: 'warning',
  done: 'success',
  passed: 'success',
  failed: 'danger',
  pendente: 'neutral',
  em_andamento: 'info',
  feito: 'success',
  recusado: 'danger',
  erro: 'danger',
};

const LABELS: Record<string, string> = {
  draft: 'rascunho',
  refined: 'refinada',
  approved: 'aprovada',
  planned: 'planejada',
  implemented: 'implementada',
  archived: 'arquivada',
  cancelled: 'cancelada',
  promoted: 'promovida',
  pending: 'pendente',
  queued: 'na fila',
  in_progress: 'em execução',
  awaiting_review: 'aguardando conferência',
  executed: 'pronta para finalizar',
  validating: 'validando',
  blocked: 'bloqueada',
  done: 'concluída',
  passed: 'passou',
  failed: 'falhou',
  pendente: 'pendente',
  em_andamento: 'em andamento',
  feito: 'feito',
  recusado: 'recusado',
  coletado: 'coletado',
  erro: 'erro',
  painel: 'pelo painel',
  chat: 'pelo chat',
  agente: 'pelo agente',
  usuário: 'pelo usuário',
};

/** Nome e cor de cada estado da história, que difere do status de mesmo nome na spec e na tarefa. */
export const STORY_STATES: Record<StoryState, { label: string; tone: BadgeTone }> = {
  cancelled: { label: 'cancelada', tone: 'danger' },
  accepted: { label: 'aceita', tone: 'success' },
  ready: { label: 'pronta para o aceite', tone: 'warning' },
  rejected: { label: 'em correção', tone: 'danger' },
  in_progress: { label: 'em execução', tone: 'info' },
  held: { label: 'à espera de aceite', tone: 'neutral' },
  planned: { label: 'a fazer', tone: 'neutral' },
};

/** Nome e cor da situação de cada evidência da história. */
export const STORY_SITUATIONS: Record<StorySituation, { label: string; tone: BadgeTone }> = {
  accepted: { label: 'aceita', tone: 'success' },
  machine: { label: 'aprovada pela máquina', tone: 'success' },
  unseen: { label: 'aprovada pela máquina, ainda não olhada', tone: 'info' },
  generated: { label: 'gerada', tone: 'neutral' },
  to_review: { label: 'por conferir', tone: 'warning' },
  to_test: { label: 'por testar', tone: 'warning' },
  blocked: { label: 'bloqueada', tone: 'warning' },
  rejected: { label: 'recusada', tone: 'danger' },
  failed: { label: 'reprovada', tone: 'danger' },
  absent: { label: 'não gerada', tone: 'neutral' },
};

const withoutSeparators = (value: string): string => value.replace(/[-_]+/g, ' ');

export const statusTone = (status: string): BadgeTone => TONES[status] ?? 'neutral';
export const statusLabel = (status: string): string => LABELS[status] ?? (withoutSeparators(status) || '—');

/** O selo "Arquivada" só entra quando o status já não diz isso; "cancelada" e "implementada" ainda precisam dele. */
export const showArchivedBadge = (status: string, archived: boolean): boolean => archived && status !== 'archived';

/** Seções do quadro, na ordem do fluxo de uma tarefa; `approved` e `ready` são os dois lados do status `approved`. */
export const BOARD_SECTIONS: { id: string; label: string; statuses: string[] }[] = [
  { id: 'pending', label: 'Para aprovar', statuses: ['pending'] },
  { id: 'approved', label: 'Aprovadas', statuses: ['approved'] },
  { id: 'ready', label: 'Prontas para execução', statuses: ['approved'] },
  { id: 'queued', label: 'Na fila', statuses: ['queued'] },
  { id: 'running', label: 'Em execução', statuses: ['in_progress'] },
  { id: 'awaiting_review', label: 'Aguardando conferência', statuses: ['awaiting_review'] },
  { id: 'executed', label: 'Prontas para finalizar', statuses: ['executed'] },
  { id: 'validating', label: 'Em validação', statuses: ['validating'] },
  { id: 'blocked', label: 'Bloqueadas', statuses: ['blocked'] },
  { id: 'done', label: 'Concluídas', statuses: ['done'] },
  { id: 'cancelled', label: 'Canceladas', statuses: ['cancelled'] },
];

const CLOSED_TASK_STATUSES = ['done', 'cancelled'];

/** Tarefa fechada: concluída ou cancelada (SPEC-119). */
export const isClosedTask = (status: string): boolean => CLOSED_TASK_STATUSES.includes(status);

/** As tarefas que entram nas contagens: sem as canceladas. */
export const countedTasks = <T extends { status: string }>(tasks: T[]): T[] => tasks.filter((task) => task.status !== 'cancelled');
