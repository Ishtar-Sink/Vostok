import { describe, expect, it } from 'vitest';
import type { WaitingItem } from './pending-queues';
import { countOf, evidenceTotal, homeSummary } from './home-summary';

let sequence = 0;
const item = (verb: WaitingItem['verb'], evidences?: number): WaitingItem => {
  sequence += 1;
  return { key: `${verb}${String(sequence)}`, verb, action: 'x', level: 'task', itemId: 'SPEC-001 · TASK-01', title: 't', href: '/', evidences };
};

describe('homeSummary', () => {
  it('monta a frase com um trecho por tipo', () => {
    const attention = [item('unblock'), item('review', 10), item('review', 20), item('review', 10)];
    const approvals = Array.from({ length: 10 }, () => item('approve'));
    expect(homeSummary(attention, approvals)).toEqual({ total: 14, text: 'pendências: 1 bloqueio, 3 conferências (40 evidências), 10 aprovações.' });
    expect(evidenceTotal(attention)).toBe(40);
  });

  it('conta as tarefas das linhas agrupadas, como o selo do Início', () => {
    const grouped = { ...item('approve'), quantity: '3 tarefas' };
    const single = { ...item('approve'), quantity: '1 tarefa' };
    expect(homeSummary([], [grouped, single, item('approve')])).toEqual({ total: 5, text: 'pendências: 5 aprovações.' });
  });

  it('usa o singular', () => {
    expect(homeSummary([item('review', 1)], [])).toEqual({ total: 1, text: 'pendência: 1 conferência (1 evidência).' });
  });

  it('omite o tipo sem itens', () => {
    expect(homeSummary([], [item('approve'), item('approve')])).toEqual({ total: 2, text: 'pendências: 2 aprovações.' });
    expect(homeSummary([], [])).toEqual({ total: 0, text: '' });
  });

  it('countOf conta as tarefas de cada linha, e a linha sem quantidade vale 1', () => {
    const grouped = { ...item('approve'), quantity: '3 tarefas' };
    expect(countOf([grouped, item('approve'), { ...item('approve'), quantity: '1 tarefa' }])).toBe(5);
    expect(countOf([])).toBe(0);
  });
});
