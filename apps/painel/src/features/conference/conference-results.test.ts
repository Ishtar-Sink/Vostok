import { describe, expect, it } from 'vitest';
import type { OpenSpec } from '../../shared/api';
import type { ConferenceQueue } from '../../shared/review-queue-api';
import { resultCounts, sessionOf, type Decision } from './conference-queue';
import { chatPhrases, exitLabel, taskResults, totalText } from './conference-results';

const ev = (id: string) => ({ id, title: id, type: 'log' as const, notes: {}, hash: 'h' });

const QUEUE: ConferenceQueue = {
  total: 4,
  tasks: [
    { spec: 'SPEC-001', spec_title: 'Painel', task: 'TASK-01', task_title: 'Casca', evidences: [ev('EV-01'), ev('EV-02')] },
    { spec: 'SPEC-001', spec_title: 'Painel', task: 'TASK-02', task_title: 'Início', evidences: [ev('EV-01')] },
    { spec: 'SPEC-002', spec_title: 'Outra', task: 'TASK-01', task_title: 'Busca', evidences: [ev('EV-03')] },
  ],
};
const session = sessionOf(QUEUE, { spec: null, task: null, evidence: null });
const [first, second, third, fourth] = ['SPEC-001/TASK-01/EV-01', 'SPEC-001/TASK-01/EV-02', 'SPEC-001/TASK-02/EV-01', 'SPEC-002/TASK-01/EV-03'];

const decided = (...pairs: [string, Decision][]) => new Map(pairs);
const outcomes = (decisions: Map<string, Decision>, skipped: string[] = [], specs: OpenSpec[] = []) =>
  taskResults(session, decisions, new Set(skipped), specs).map((result) => [result.task, result.summary, result.outcome.label]);

function overviewWith(counts: { recusadas: number; nao_geradas: number }): OpenSpec[] {
  return [{ meta: { id: 'SPEC-001' }, tasks: [{ id: 'TASK-02', evidence_counts: { a_conferir: 0, conferidas: 1, ...counts } }] }] as unknown as OpenSpec[];
}

describe('resultado da conferência', () => {
  it('aceita fica pronta, recusada volta para correção e pulada fica incompleta', () => {
    expect(outcomes(decided([first, 'aceita'], [second, 'aceita'], [third, 'recusada']), [fourth])).toEqual([
      ['TASK-01', '2 aceitas', 'pronta para finalizar'],
      ['TASK-02', '1 recusada', 'volta para correção'],
      ['TASK-01', '1 pulada', 'conferência incompleta'],
    ]);
  });

  it('a recusada vence a pulada na mesma tarefa', () => {
    expect(outcomes(decided([first, 'recusada']), [second])[0]).toEqual(['TASK-01', '1 recusada · 1 pulada', 'volta para correção']);
  });

  it('a recusada de antes e a não gerada contam no resultado da tarefa', () => {
    const all = decided([first, 'aceita'], [second, 'aceita'], [third, 'aceita'], [fourth, 'aceita']);
    expect(outcomes(all, [], overviewWith({ recusadas: 1, nao_geradas: 0 }))[1][2]).toBe('volta para correção');
    expect(outcomes(all, [], overviewWith({ recusadas: 0, nao_geradas: 1 }))[1][2]).toBe('conferência incompleta');
    expect(outcomes(all, [], overviewWith({ recusadas: 0, nao_geradas: 0 }))[1][2]).toBe('pronta para finalizar');
  });

  it('o total omite o que é zero e conta as tarefas', () => {
    const decisions = decided([first, 'aceita'], [second, 'aceita'], [third, 'recusada']);
    expect(totalText(session, resultCounts(session.items, decisions, new Set([fourth])))).toBe('2 aceitas · 1 recusada · 1 pulada · 3 tarefas');
    expect(totalText(session, resultCounts(session.items, decided([first, 'aceita']), new Set()))).toBe('1 aceita · 3 tarefas');
  });

  it('a pulada que depois foi decidida conta só como decidida', () => {
    expect(resultCounts(session.items, decided([first, 'aceita']), new Set([first, second]))).toEqual({ accepted: 1, rejected: 0, blocked: 0, skipped: 1 });
  });

  it('há uma frase para o chat por spec da fila', () => {
    expect(chatPhrases(session)).toEqual(['conferi a SPEC-001', 'conferi a SPEC-002']);
  });

  it('o botão de saída diz as pendências que restam', () => {
    expect([0, 1, 12].map(exitLabel)).toEqual(['Início', 'Início (1 pendência)', 'Início (12 pendências)']);
  });

  it('o bloqueio deixa a conferência incompleta', () => {
    expect(outcomes(decided([first, 'aceita'], [second, 'bloqueada']))[0]).toEqual(['TASK-01', '1 aceita · 1 bloqueada', 'conferência incompleta']);
    expect(outcomes(decided([first, 'recusada'], [second, 'bloqueada']))[0]).toEqual(['TASK-01', '1 recusada · 1 bloqueada', 'volta para correção']);
    const before = [{ meta: { id: 'SPEC-001' }, tasks: [{ id: 'TASK-02', evidence_counts: { a_conferir: 0, nao_geradas: 0, recusadas: 0, conferidas: 1, bloqueadas: 1 } }] }] as unknown as OpenSpec[];
    expect(outcomes(decided([third, 'aceita']), [], before)[1][2]).toBe('conferência incompleta');
  });
});
