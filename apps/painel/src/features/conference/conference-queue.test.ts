import { describe, expect, it } from 'vitest';
import type { ConferenceQueue } from '../../shared/review-queue-api';
import { decidedText, handoffText, itemKey, nextUndecided, positionText, sessionOf, settledKeys, skipToEnd, taskSegments, type Decision } from './conference-queue';

const ev = (id: string, title: string) => ({ id, title, type: 'log' as const, notes: {}, hash: 'h' });

const QUEUE: ConferenceQueue = {
  total: 4,
  tasks: [
    { spec: 'SPEC-001', spec_title: 'Painel', task: 'TASK-01', task_title: 'Casca', evidences: [ev('EV-01', 'Log da casca'), ev('EV-02', 'Tela da casca')] },
    { spec: 'SPEC-001', spec_title: 'Painel', task: 'TASK-02', task_title: 'Início', evidences: [ev('EV-01', 'Log do Início')] },
    { spec: 'SPEC-002', spec_title: 'Outra', task: 'TASK-01', task_title: 'Busca', evidences: [ev('EV-03', 'Log da busca')] },
  ],
};

const NO_ENTRY = { spec: null, task: null, evidence: null };

function decided(...pairs: [string, Decision][]): Map<string, Decision> {
  return new Map(pairs);
}

describe('fila da conferência', () => {
  const session = sessionOf(QUEUE, NO_ENTRY);
  const { items } = session;

  it('sem entrada segue a ordem do Início e começa na primeira', () => {
    expect(session.start).toBe(0);
    expect(items.map(itemKey)).toEqual(['SPEC-001/TASK-01/EV-01', 'SPEC-001/TASK-01/EV-02', 'SPEC-001/TASK-02/EV-01', 'SPEC-002/TASK-01/EV-03']);
  });

  it('a entrada da tarefa põe a tarefa na frente e as outras dão a volta', () => {
    const rotated = sessionOf(QUEUE, { spec: 'SPEC-001', task: 'TASK-02', evidence: null });
    expect(rotated.tasks.map((t) => t.task)).toEqual(['TASK-02', 'TASK-01', 'TASK-01']);
    expect(rotated.tasks.map((t) => t.spec)).toEqual(['SPEC-001', 'SPEC-002', 'SPEC-001']);
    expect(rotated.start).toBe(0);
  });

  it('a entrada só da spec começa na primeira tarefa dela', () => {
    const bySpec = sessionOf(QUEUE, { spec: 'SPEC-002', task: null, evidence: null });
    expect(itemKey(bySpec.items[0])).toBe('SPEC-002/TASK-01/EV-03');
  });

  it('a entrada da evidência começa nela dentro da tarefa', () => {
    expect(sessionOf(QUEUE, { spec: 'SPEC-001', task: 'TASK-01', evidence: 'EV-02' }).start).toBe(1);
  });

  it('a entrada fora da fila começa no início da fila', () => {
    const outside = sessionOf(QUEUE, { spec: 'SPEC-009', task: 'TASK-01', evidence: 'EV-02' });
    expect(outside.start).toBe(0);
    expect(itemKey(outside.items[0])).toBe('SPEC-001/TASK-01/EV-01');
  });

  it('a posição diz o lugar na fila e na tarefa', () => {
    expect(positionText(items, 1)).toBe('2 de 4 · TASK-01: 2 de 2');
    expect(positionText(items, 2)).toBe('3 de 4 · TASK-02: 1 de 1');
  });

  it('conta as decididas da fila', () => {
    expect(decidedText(decided(['a', 'aceita']), 4)).toBe('1 de 4 decididas');
  });

  it('a próxima sem decisão segue em frente e dá a volta', () => {
    expect(nextUndecided(items, 0, decided(['SPEC-001/TASK-01/EV-02', 'aceita']))).toBe(2);
    expect(nextUndecided(items, 3, decided([itemKey(items[2]), 'aceita'], [itemKey(items[3]), 'recusada']))).toBe(0);
  });

  it('sem outra sem decisão a próxima é null', () => {
    const others = decided([itemKey(items[0]), 'aceita'], [itemKey(items[2]), 'aceita'], [itemKey(items[3]), 'recusada']);
    expect(nextUndecided(items, 1, others)).toBeNull();
  });

  it('o aviso da troca diz o resultado da tarefa e a próxima', () => {
    const decisions = decided([itemKey(items[0]), 'aceita'], [itemKey(items[1]), 'recusada']);
    expect(handoffText(session, decisions, items[1], items[2])).toBe('TASK-01: 1 aceita, 1 recusada. Próxima: TASK-02 · Início');
  });

  it('pular manda a evidência para o fim da fila', () => {
    const moved = skipToEnd(items, 0, decided());
    expect(moved?.index).toBe(0);
    expect(moved?.items).toEqual([items[1], items[2], items[3], items[0]]);
  });

  it('pular com a seguinte já decidida segue para a primeira sem decisão', () => {
    const moved = skipToEnd(items, 0, decided([itemKey(items[1]), 'aceita']));
    expect(moved?.index).toBe(1);
    expect(moved?.items[moved.index]).toBe(items[2]);
  });

  it('pular sem outra a conferir devolve null', () => {
    const others = decided([itemKey(items[0]), 'aceita'], [itemKey(items[2]), 'aceita'], [itemKey(items[3]), 'recusada']);
    expect(skipToEnd(items, 1, others)).toBeNull();
  });

  it('a fila não oferece de novo as puladas', () => {
    const settled = settledKeys(decided([itemKey(items[1]), 'aceita']), new Set([itemKey(items[0]), itemKey(items[2])]));
    expect(nextUndecided(items, 1, settled)).toBe(3);
    expect(skipToEnd(items, 3, settled)).toBeNull();
  });

  it('o aviso da troca conta as puladas', () => {
    const decisions = decided([itemKey(items[0]), 'aceita']);
    expect(handoffText(session, decisions, items[1], items[2], new Set([itemKey(items[1])]))).toBe(
      'TASK-01: 1 aceita, 1 pulada. Próxima: TASK-02 · Início',
    );
    expect(handoffText(session, decided(), items[1], items[2], new Set([itemKey(items[0]), itemKey(items[1])]))).toBe(
      'TASK-01: 2 puladas. Próxima: TASK-02 · Início',
    );
  });

  it('o aviso usa o plural e omite o que é zero', () => {
    const decisions = decided([itemKey(items[0]), 'aceita'], [itemKey(items[1]), 'aceita']);
    expect(handoffText(session, decisions, items[1], items[2])).toBe('TASK-01: 2 aceitas. Próxima: TASK-02 · Início');
  });

  it('a barra tem um segmento por tarefa com o tom do andamento', () => {
    const decisions = decided([itemKey(items[0]), 'aceita'], [itemKey(items[1]), 'recusada']);
    const segments = taskSegments(session, decisions, items[2]);
    expect(segments.map((s) => [s.label, s.value, s.tone])).toEqual([
      ['TASK-01', 2, 'success'],
      ['TASK-02', 1, 'primary'],
      ['TASK-01', 1, 'neutral'],
    ]);
  });
});
