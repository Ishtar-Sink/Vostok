import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import type { ReviewStatus, TaskDetail } from '../../../shared/api';
import { EvidenceList } from '../evidence-list/evidence-list';

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  history.replaceState(null, '', '/');
});

const detail = (reviewStatus: ReviewStatus, over: Partial<TaskDetail> = {}): TaskDetail => ({
  spec: 'SPEC-001',
  state: { id: 'TASK-02', status: 'awaiting_review' },
  files: {},
  evidence: [{ name: 'a.txt', path: 'x/a.txt', size: 1 }],
  reviews: [{ id: 'EV-01', name: 'a.txt', kind: 'automática', status: reviewStatus, reason: '', reviewed_at: '' }],
  ...over,
});

async function openEvidence(task: TaskDetail, total: number) {
  const fetchMock = vi.fn((url: string) => Promise.resolve(url === '/api/conferencia' ? Response.json({ total, tasks: [] }) : new Response('ok')));
  vi.stubGlobal('fetch', fetchMock);
  render(<EvidenceList detail={task} headingId="e" />);
  fireEvent.click(screen.getByText('a.txt').closest('button') as HTMLElement);
  await screen.findByRole('dialog', { name: 'a.txt' });
  await waitFor(() => expect(fetchMock).toHaveBeenCalledWith('/api/conferencia'));
}

const continueButton = () => screen.queryByRole('button', { name: 'Continuar na fila' });

describe('evidência fora da fila', () => {
  it.each(['conferida', 'recusada', 'sem aval', 'não gerada'] as const)('a %s abre no visor da tarefa e Continuar na fila leva à conferência', async (status) => {
    await openEvidence(detail(status), 3);
    fireEvent.click(await screen.findByRole('button', { name: 'Continuar na fila' }));
    expect(window.location.pathname + window.location.search).toBe('/conferir?spec=SPEC-001&tarefa=TASK-02');
  });

  it('com a fila vazia não mostra Continuar na fila', async () => {
    await openEvidence(detail('conferida'), 0);
    expect(await screen.findByRole('button', { name: 'Retirar conferência' })).toBeTruthy();
    expect(continueButton()).toBeNull();
  });

  it('a de tarefa arquivada abre no mesmo visor sem ações, mesmo a conferir', async () => {
    await openEvidence(detail('a conferir', { archived: true }), 3);
    expect(await screen.findByRole('button', { name: 'Continuar na fila' })).toBeTruthy();
    expect(window.location.pathname).toBe('/');
    for (const name of ['Aceitar', 'Recusar', 'Pular']) expect(screen.queryByRole('button', { name })).toBeNull();
    cleanup();
    await openEvidence(detail('conferida', { archived: true }), 0);
    expect(continueButton()).toBeNull();
    expect(screen.queryByRole('button', { name: 'Retirar conferência' })).toBeNull();
  });
});
