import type { WaitingItem } from './pending-queues';

const plural = (count: number, one: string, many: string) => (count === 1 ? one : many);

export function evidenceTotal(items: WaitingItem[]): number {
  return items.filter((item) => item.verb === 'review').reduce((sum, item) => sum + (item.evidences ?? 0), 0);
}

/** Tarefas que a linha representa: a linha agrupada traz `3 tarefas`, as demais valem 1. */
const itemCount = (item: WaitingItem) => Number.parseInt(item.quantity ?? '', 10) || 1;
export const countOf = (items: WaitingItem[]) => items.reduce((sum, item) => sum + itemCount(item), 0);

/** A frase de resumo do Início, com um trecho por tipo de pendência. */
export function homeSummary(attention: WaitingItem[], approvals: WaitingItem[]): { total: number; text: string } {
  const count = (verb: WaitingItem['verb']) => countOf(attention.filter((item) => item.verb === verb));
  const blocked = count('unblock');
  const reviews = count('review');
  const evidences = evidenceTotal(attention);
  const approvalCount = countOf(approvals);
  const parts = [
    blocked > 0 ? `${String(blocked)} ${plural(blocked, 'bloqueio', 'bloqueios')}` : '',
    reviews > 0 ? `${String(reviews)} ${plural(reviews, 'conferência', 'conferências')} (${String(evidences)} ${plural(evidences, 'evidência', 'evidências')})` : '',
    approvalCount > 0 ? `${String(approvalCount)} ${plural(approvalCount, 'aprovação', 'aprovações')}` : '',
  ].filter(Boolean);
  const total = countOf(attention) + approvalCount;
  return { total, text: total === 0 ? '' : `${plural(total, 'pendência', 'pendências')}: ${parts.join(', ')}.` };
}
