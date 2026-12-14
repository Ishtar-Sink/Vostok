import { afterEach, describe, expect, it } from 'vitest';
import { renderHook } from '@testing-library/react';
import { lineageItems } from '../layout/lineage';
import { parseRoute, useRoute } from './router';
import { DEFAULT_WORK_PARAMS } from './work-address';

afterEach(() => window.history.pushState(null, '', '/'));

describe('rotas do Trabalho e da conferência', () => {
  it('lê o Trabalho com os filtros do endereço', () => {
    expect(parseRoute('/trabalho')).toEqual({ page: 'work', params: DEFAULT_WORK_PARAMS });
    expect(parseRoute('/trabalho', '?vista=lista&nivel=tarefas&estado=todas&pendencia=1&busca=onda')).toEqual({
      page: 'work',
      params: { view: 'lista', level: 'tarefas', state: 'todas', pending: true, search: 'onda' },
    });
    expect(parseRoute('/trabalho/x')).toEqual({ page: 'missing' });
  });

  it('lê a conferência com a entrada do endereço', () => {
    expect(parseRoute('/conferir')).toEqual({ page: 'conference', entry: { spec: null, task: null, evidence: null } });
    expect(parseRoute('/conferir', '?spec=SPEC-117&tarefa=TASK-15&evidencia=EV-02')).toEqual({
      page: 'conference',
      entry: { spec: 'SPEC-117', task: 'TASK-15', evidence: 'EV-02' },
    });
    expect(parseRoute('/conferir/x')).toEqual({ page: 'missing' });
  });
});

describe('aba no endereço do item', () => {
  it('lê a aba de cada nível', () => {
    expect(parseRoute('/projetos/PRJ-001', '?aba=pendencias')).toEqual({ page: 'project', id: 'PRJ-001', tab: 'pendencias' });
    expect(parseRoute('/specs/SPEC-117', '?aba=evidencias')).toEqual({ page: 'spec', id: 'SPEC-117', view: 'documento', tab: 'evidencias' });
    expect(parseRoute('/tarefas/SPEC-117/TASK-15', '?aba=mudancas')).toEqual({ page: 'task', spec: 'SPEC-117', task: 'TASK-15', tab: 'mudancas' });
  });

  it('ignora a aba que não vale', () => {
    for (const search of ['?aba=mudancas', '?aba=lixo', '']) {
      const route = parseRoute('/specs/SPEC-117', search);
      expect(route).toEqual({ page: 'spec', id: 'SPEC-117', view: 'documento' });
      expect('tab' in route).toBe(false);
    }
  });

  it('mantém a vista do plano com a aba', () => {
    expect(parseRoute('/specs/SPEC-117/plano', '?aba=dados')).toEqual({ page: 'spec', id: 'SPEC-117', view: 'plano', tab: 'dados' });
  });
});

describe('trilha e leitura do endereço', () => {
  it('desenha a trilha das rotas novas', () => {
    expect(lineageItems({ page: 'work', params: DEFAULT_WORK_PARAMS }, [], 'Loja').map((item) => item.label)).toEqual(['Loja', 'Trabalho']);
    expect(lineageItems({ page: 'conference', entry: { spec: null, task: null, evidence: null } }, [], 'Loja').map((item) => item.label)).toEqual(['Início', 'Conferir']);
  });

  it('useRoute lê o search do endereço', () => {
    window.history.pushState(null, '', '/trabalho?vista=quadro');
    const { result } = renderHook(() => useRoute());
    expect(result.current).toEqual({ page: 'work', params: { ...DEFAULT_WORK_PARAMS, view: 'quadro' } });
  });
});
