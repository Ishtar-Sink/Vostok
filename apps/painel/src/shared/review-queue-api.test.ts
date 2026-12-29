import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderHook, waitFor } from '@testing-library/react';
import { CONFERENCE_URL, LATER_URL, useConferenceQueue, type ConferenceQueue } from './review-queue-api';

const QUEUE: ConferenceQueue = {
  total: 2,
  tasks: [
    {
      spec: 'SPEC-117',
      spec_title: 'Casca nova',
      task: 'TASK-15',
      task_title: 'Início',
      evidences: [
        { id: 'EV-01', title: 'Linha do Início', type: 'print', notes: { Falha: 'sem a linha' }, hash: 'abc12345' },
        { id: 'EV-02', title: 'Resumo em uma frase', type: 'log', notes: {}, hash: 'def67890' },
      ],
    },
  ],
};

function stubFetch(response: Response) {
  const fake = vi.fn(() => Promise.resolve(response.clone()));
  vi.stubGlobal('fetch', fake);
  return fake;
}

afterEach(() => vi.unstubAllGlobals());

describe('useConferenceQueue', () => {
  it('lê a fila do endereço de conferência', async () => {
    const fake = stubFetch(new Response(JSON.stringify(QUEUE)));
    const { result } = renderHook(() => useConferenceQueue(0));
    await waitFor(() => expect(result.current.kind).toBe('ready'));
    expect(result.current).toMatchObject({ kind: 'ready', data: QUEUE });
    expect(fake).toHaveBeenCalledWith(CONFERENCE_URL);
    expect(CONFERENCE_URL).toBe('/api/conferencia');
  });

  it('lê a lista para olhar depois pelo endereço próprio', async () => {
    const fake = stubFetch(new Response(JSON.stringify(QUEUE)));
    const { result } = renderHook(() => useConferenceQueue(0, true));
    await waitFor(() => expect(result.current.kind).toBe('ready'));
    expect(fake).toHaveBeenCalledWith(LATER_URL);
    expect(LATER_URL).toBe('/api/conferencia?lista=depois');
  });

  it('mostra o erro quando a leitura falha', async () => {
    stubFetch(new Response('', { status: 500 }));
    const { result } = renderHook(() => useConferenceQueue(0));
    await waitFor(() => expect(result.current.kind).toBe('error'));
    expect(result.current).toMatchObject({ kind: 'error', message: 'Erro 500.' });
  });

  it('busca de novo quando a versão muda', async () => {
    const fake = stubFetch(new Response(JSON.stringify(QUEUE)));
    const { result, rerender } = renderHook(({ version }) => useConferenceQueue(version), { initialProps: { version: 0 } });
    await waitFor(() => expect(result.current.kind).toBe('ready'));
    rerender({ version: 1 });
    await waitFor(() => expect(fake).toHaveBeenCalledTimes(2));
  });
});
