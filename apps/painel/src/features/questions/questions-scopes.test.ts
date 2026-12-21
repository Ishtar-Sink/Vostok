import { cleanup, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { isUnresolved } from './questions-rules';
import { openLabel, useQuestionScopes } from './questions-scopes';
import { mockFetch, question } from './questions-test-data';
import type { QuestionState } from './questions-types';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const SCOPES = { escopos: [{ escopo: 'SPEC-001', titulo: 'Painel novo', abertas: 4 }] };

describe('useQuestionScopes', () => {
  it('useQuestionScopes devolve os escopos do servidor', async () => {
    mockFetch({ 'GET /api/perguntas': { status: 200, json: SCOPES } });
    const { result } = renderHook(() => useQuestionScopes(0));
    await waitFor(() => expect(result.current).toEqual(SCOPES.escopos));
  });

  it('useQuestionScopes devolve lista vazia enquanto carrega e quando a leitura falha', async () => {
    const calls = mockFetch({ 'GET /api/perguntas': { status: 500, text: 'disco' } });
    const { result } = renderHook(() => useQuestionScopes(0));
    expect(result.current).toEqual([]);
    await waitFor(() => expect(calls).toHaveLength(1));
    await Promise.resolve();
    expect(result.current).toEqual([]);
  });

  it('useQuestionScopes busca de novo a cada version', async () => {
    const calls = mockFetch({ 'GET /api/perguntas': { status: 200, json: SCOPES } });
    const { rerender } = renderHook(({ version }) => useQuestionScopes(version), { initialProps: { version: 0 } });
    await waitFor(() => expect(calls).toHaveLength(1));
    rerender({ version: 1 });
    await waitFor(() => expect(calls).toHaveLength(2));
  });
});

describe('openLabel', () => {
  it('openLabel usa o singular para 1 e o plural nos demais', () => {
    expect(openLabel(1)).toBe('1 pergunta');
    expect(openLabel(4)).toBe('4 perguntas');
    expect(openLabel(0)).toBe('0 perguntas');
  });
});

describe('abertas do servidor', () => {
  it('a contagem do servidor usa os mesmos estados de isUnresolved', () => {
    const states: QuestionState[] = ['pendente', 'respondida', 'bloqueada', 'nao_se_aplica', 'rever'];
    const open = states.filter((estado) => isUnresolved(question({ estado })));
    expect(open).toEqual(['pendente', 'rever']);
  });
});
