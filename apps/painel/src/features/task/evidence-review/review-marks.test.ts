import { describe, expect, it } from 'vitest';
import { acceptHint, marksBody, marksFrom, marksState, rejectHint, requiredItems } from './review-marks';

const items = (total: number) => Array.from({ length: total }, (_, index) => String(index + 1));

describe('marcas da conferência', () => {
  it('marksState lista os itens sem marca e os que falharam', () => {
    expect(marksState(items(4), { 1: 'ok', 3: 'fail' })).toEqual({ complete: false, failed: ['3'], blocked: [], missing: ['2', '4'] });
  });

  it('marksState só fica completo com todos marcados e nenhum falhou', () => {
    expect(marksState(items(3), { 1: 'ok', 2: 'na', 3: 'ok' })).toEqual({ complete: true, failed: [], blocked: [], missing: [] });
    expect(marksState(items(2), { 1: 'ok', 2: 'fail' }).complete).toBe(false);
    expect(marksState(items(2), { 1: 'ok' }).complete).toBe(false);
  });

  it('marksBody troca fail por falhou e devolve undefined sem marcas', () => {
    expect(marksBody({ 1: 'ok', 2: 'fail', 3: 'na' })).toEqual({ '1': 'ok', '2': 'falhou', '3': 'na' });
    expect(marksBody({})).toBeUndefined();
  });

  it('acceptHint explica o item sem marca e o item que falhou', () => {
    expect(acceptHint(marksState(items(3), { 1: 'ok', 2: 'ok' }))).toBe('Marque o item 3 para aceitar.');
    expect(acceptHint(marksState(items(3), { 2: 'ok' }))).toBe('Marque os itens 1, 3 para aceitar.');
    expect(acceptHint(marksState(items(3), { 1: 'ok', 2: 'ok', 3: 'fail' }))).toBe('Item 3 falhou: só a recusa segue.');
    expect(acceptHint(marksState(items(3), { 2: 'fail', 3: 'fail' }))).toBe('Itens 2, 3 falharam: só a recusa segue.');
    expect(acceptHint(marksState(items(3), { 3: 'fail' }))).toBe('Item 3 falhou: só a recusa segue.');
    expect(acceptHint(marksState(items(1), { 1: 'ok' }))).toBe('');
  });

  it('rejectHint cita os itens que falharam', () => {
    expect(rejectHint(marksState(items(3), { 3: 'fail' }))).toBe('Item 3 falhou: o painel grava o número no começo do motivo.');
    expect(rejectHint(marksState(items(3), { 2: 'fail', 3: 'fail' }))).toBe('Itens 2, 3 falharam: o painel grava os números no começo do motivo.');
    expect(rejectHint(marksState(items(3), { 1: 'ok' }))).toBe('');
  });

  it('as bloqueadas impedem o aceite sem contar como falha', () => {
    const state = marksState(['1', 'B1'], { B1: 'blocked', '1': 'ok', A1: 'blocked' });
    expect(state).toEqual({ complete: false, failed: [], blocked: ['A1', 'B1'], missing: [] });
    expect(acceptHint(marksState(['1', 'B1'], { '1': 'ok', B1: 'blocked' }))).toBe('Item B1 bloqueado: o aceite não segue.');
    expect(acceptHint(state)).toBe('Itens A1, B1 bloqueados: o aceite não segue.');
    expect(acceptHint(marksState(['1', 'B1'], { '1': 'fail', B1: 'blocked' }))).toBe('Item 1 falhou: só a recusa segue.');
    expect(marksBody({ '1': 'ok', B1: 'blocked' })).toEqual({ '1': 'ok', B1: 'bloqueado' });
  });

  it('a falha do Antes não conta', () => {
    expect(marksState(['1'], { A1: 'fail', '1': 'ok' })).toEqual({ complete: true, failed: [], blocked: [], missing: [] });
    expect(marksState([], { A1: 'fail' }).complete).toBe(true);
  });

  it('requiredItems junta as bordas em lista só no teste manual', () => {
    const notes = { before: ['Antes.'], must: ['Um.', 'Dois.'], edgeItems: ['Borda.'] };
    expect(requiredItems(notes, true)).toEqual(['1', '2', 'B1']);
    expect(requiredItems(notes, false)).toEqual(['1', '2']);
    expect(requiredItems({}, true)).toEqual([]);
  });

  it('marksFrom traz as marcas do servidor e ignora valor desconhecido', () => {
    expect(marksFrom({ A1: 'ok', '1': 'falhou', '2': 'na', B1: 'bloqueado', B2: 'outra' })).toEqual({ A1: 'ok', '1': 'fail', '2': 'na', B1: 'blocked' });
  });
});
