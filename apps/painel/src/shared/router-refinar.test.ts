import { describe, expect, it } from 'vitest';
import { parseRoute } from './router';

describe('parseRoute de /refinar', () => {
  it('parseRoute abre /refinar/SPEC-001 como a tela de perguntas', () => {
    expect(parseRoute('/refinar/SPEC-001')).toEqual({ page: 'questions', scope: 'SPEC-001', view: null });
  });

  it('parseRoute leva a pergunta de ?pergunta=Q-03', () => {
    expect(parseRoute('/refinar/SPEC-001', '?pergunta=Q-03')).toEqual({ page: 'questions', scope: 'SPEC-001', view: 'Q-03' });
  });

  it('parseRoute decodifica a herdada ?pergunta=PRJ-001%2FQ-01', () => {
    expect(parseRoute('/refinar/SPEC-001', '?pergunta=PRJ-001%2FQ-01')).toEqual({ page: 'questions', scope: 'SPEC-001', view: 'PRJ-001/Q-01' });
  });

  it('parseRoute abre /refinar/PRJ-001', () => {
    expect(parseRoute('/refinar/PRJ-001')).toEqual({ page: 'questions', scope: 'PRJ-001', view: null });
  });

  it('parseRoute recusa escopo que não é SPEC nem PRJ', () => {
    expect(parseRoute('/refinar/TASK-01')).toEqual({ page: 'missing' });
    expect(parseRoute('/refinar/spec-1')).toEqual({ page: 'missing' });
  });

  it('parseRoute recusa /refinar sem escopo e /refinar/SPEC-001/x', () => {
    expect(parseRoute('/refinar')).toEqual({ page: 'missing' });
    expect(parseRoute('/refinar/SPEC-001/x')).toEqual({ page: 'missing' });
  });
});
