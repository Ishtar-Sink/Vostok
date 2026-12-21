import { describe, expect, it } from 'vitest';
import { acceptHint, marksBody, marksState, rejectHint } from './review-marks';

describe('marcas da conferência', () => {
  it('marksState lista os itens sem marca e os que falharam', () => {
    expect(marksState(4, { 1: 'ok', 3: 'fail' })).toEqual({ complete: false, failed: [3], missing: [2, 4] });
  });

  it('marksState só fica completo com todos marcados e nenhum falhou', () => {
    expect(marksState(3, { 1: 'ok', 2: 'na', 3: 'ok' })).toEqual({ complete: true, failed: [], missing: [] });
    expect(marksState(2, { 1: 'ok', 2: 'fail' }).complete).toBe(false);
    expect(marksState(2, { 1: 'ok' }).complete).toBe(false);
  });

  it('marksBody troca fail por falhou e devolve undefined sem marcas', () => {
    expect(marksBody({ 1: 'ok', 2: 'fail', 3: 'na' })).toEqual({ '1': 'ok', '2': 'falhou', '3': 'na' });
    expect(marksBody({})).toBeUndefined();
  });

  it('acceptHint explica o item sem marca e o item que falhou', () => {
    expect(acceptHint(marksState(3, { 1: 'ok', 2: 'ok' }))).toBe('Marque o item 3 para aceitar.');
    expect(acceptHint(marksState(3, { 2: 'ok' }))).toBe('Marque os itens 1, 3 para aceitar.');
    expect(acceptHint(marksState(3, { 1: 'ok', 2: 'ok', 3: 'fail' }))).toBe('Item 3 falhou: só a recusa segue.');
    expect(acceptHint(marksState(3, { 2: 'fail', 3: 'fail' }))).toBe('Itens 2, 3 falharam: só a recusa segue.');
    expect(acceptHint(marksState(3, { 3: 'fail' }))).toBe('Item 3 falhou: só a recusa segue.');
    expect(acceptHint(marksState(1, { 1: 'ok' }))).toBe('');
  });

  it('rejectHint cita os itens que falharam', () => {
    expect(rejectHint(marksState(3, { 3: 'fail' }))).toBe('Item 3 falhou: o painel grava o número no começo do motivo.');
    expect(rejectHint(marksState(3, { 2: 'fail', 3: 'fail' }))).toBe('Itens 2, 3 falharam: o painel grava os números no começo do motivo.');
    expect(rejectHint(marksState(3, { 1: 'ok' }))).toBe('');
  });
});
