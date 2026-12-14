import { describe, expect, it } from 'vitest';
import { conferenceHref, DEFAULT_WORK_PARAMS, parseConferenceEntry, parseWorkParams, workHref } from './work-address';

describe('parseWorkParams', () => {
  it('devolve o padrão sem parâmetros', () => {
    expect(parseWorkParams('')).toEqual({ view: 'arvore', level: 'specs', state: 'andamento', pending: false, search: '' });
    expect(parseWorkParams('')).toEqual(DEFAULT_WORK_PARAMS);
  });

  it('lê os cinco filtros', () => {
    expect(parseWorkParams('?vista=quadro&nivel=tarefas&estado=arquivadas&pendencia=1&busca=plano+de+teste')).toEqual({
      view: 'quadro',
      level: 'tarefas',
      state: 'arquivadas',
      pending: true,
      search: 'plano de teste',
    });
  });

  it('volta ao padrão com valor desconhecido', () => {
    expect(parseWorkParams('?vista=grade&nivel=itens&estado=lixo&pendencia=sim')).toEqual(DEFAULT_WORK_PARAMS);
    expect(parseWorkParams('?busca=%20%20x%20').search).toBe('x');
  });
});

describe('workHref', () => {
  it('omite o que é padrão', () => {
    expect(workHref()).toBe('/trabalho');
    expect(workHref({ view: 'lista' })).toBe('/trabalho?vista=lista');
    expect(workHref({ view: 'arvore', state: 'andamento' })).toBe('/trabalho');
    expect(workHref({ search: '   ' })).toBe('/trabalho');
  });

  it('escreve todos os filtros fora do padrão', () => {
    expect(workHref({ view: 'quadro', level: 'tarefas', state: 'todas', pending: true, search: 'plano de teste' })).toBe(
      '/trabalho?vista=quadro&nivel=tarefas&estado=todas&pendencia=1&busca=plano+de+teste',
    );
  });

  it('ida e volta mantém os valores', () => {
    const params = { view: 'lista', level: 'tarefas', state: 'rascunhos', pending: true, search: 'a&b=c' } as const;
    expect(parseWorkParams(workHref(params).split('?')[1])).toEqual(params);
  });
});

describe('conferência', () => {
  it('lê a entrada da conferência', () => {
    expect(parseConferenceEntry('')).toEqual({ spec: null, task: null, evidence: null });
    expect(parseConferenceEntry('?spec=SPEC-117&tarefa=TASK-15&evidencia=EV-02')).toEqual({ spec: 'SPEC-117', task: 'TASK-15', evidence: 'EV-02' });
    expect(parseConferenceEntry('?spec=SPEC-117&evidencia=EV-02')).toEqual({ spec: 'SPEC-117', task: null, evidence: null });
    expect(parseConferenceEntry('?tarefa=TASK-15')).toEqual({ spec: null, task: null, evidence: null });
  });

  it('monta o endereço da conferência', () => {
    expect(conferenceHref()).toBe('/conferir');
    expect(conferenceHref({ spec: 'SPEC-117' })).toBe('/conferir?spec=SPEC-117');
    expect(conferenceHref({ spec: 'SPEC-117', task: 'TASK-15', evidence: 'EV-02' })).toBe('/conferir?spec=SPEC-117&tarefa=TASK-15&evidencia=EV-02');
    expect(conferenceHref({ task: 'TASK-15' })).toBe('/conferir');
  });
});
