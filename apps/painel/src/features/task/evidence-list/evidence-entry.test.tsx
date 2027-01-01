import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import type { EvidenceReview, TaskDetail } from '../../../shared/api';
import { EvidenceList } from './evidence-list';
const REVIEWS: EvidenceReview[] = [
  { id: 'EV-01', name: 'a.txt', kind: 'automática', status: 'a conferir', reason: '', reviewed_at: '' },
  { id: 'EV-02', name: 'b.txt', kind: 'automática', status: 'conferida', reason: '', reviewed_at: '2020-01-02' },
];
const detail = (status: string): TaskDetail => ({ spec: 'SPEC-001', state: { id: 'TASK-02', status }, files: {}, evidence: REVIEWS.map((item) => ({ name: item.name, path: `x/${item.name}`, size: 1 })), reviews: REVIEWS });
const address = () => window.location.pathname + window.location.search;
const openEvidence = (name: string) => fireEvent.click(screen.getByText(name).closest('button') as HTMLElement);
beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function showModal() { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close() { this.removeAttribute('open'); };
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});
afterEach(() => { cleanup(); localStorage.clear(); vi.unstubAllGlobals(); history.replaceState(null, '', '/'); });
describe('entrada da conferência pela evidência', () => {
  it('a evidência a conferir abre a conferência nela', () => { render(<EvidenceList detail={detail('awaiting_review')} headingId="e" />); openEvidence('a.txt'); expect(address()).toBe('/conferir?spec=SPEC-001&tarefa=TASK-02&evidencia=EV-01'); expect(screen.queryByRole('dialog')).toBeNull(); });
  it('a conferida, e a tarefa fora da fila, abrem o detalhe', async () => {
    vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response('ok'))));
    render(<EvidenceList detail={detail('awaiting_review')} headingId="e" />); openEvidence('b.txt'); expect(await screen.findByRole('dialog', { name: 'b.txt' })).toBeTruthy(); expect(address()).toBe('/'); cleanup();
    render(<EvidenceList detail={detail('in_progress')} headingId="e" />); openEvidence('a.txt'); expect(await screen.findByRole('dialog', { name: 'a.txt' })).toBeTruthy(); expect(address()).toBe('/');
  });

  it('o endereço com evidencia abre a evidência pedida', async () => {
    vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response('ok'))));
    history.replaceState(null, '', '/tarefas/SPEC-001/TASK-02?aba=evidencias&evidencia=EV-02');
    render(<EvidenceList detail={detail('done')} headingId="e" />);
    expect(await screen.findByRole('dialog', { name: 'b.txt' })).toBeTruthy();
    cleanup();
    history.replaceState(null, '', '/tarefas/SPEC-001/TASK-02?aba=evidencias&evidencia=EV-99');
    render(<EvidenceList detail={detail('done')} headingId="e" />);
    expect(screen.getByText('b.txt')).toBeTruthy();
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('fechar tira a evidencia do endereço', async () => {
    vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response('ok'))));
    history.replaceState(null, '', '/tarefas/SPEC-001/TASK-02?aba=evidencias&evidencia=EV-02');
    render(<EvidenceList detail={detail('done')} headingId="e" />);
    await screen.findByRole('dialog', { name: 'b.txt' });
    fireEvent.click(screen.getByRole('button', { name: /^Fechar/ }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(address()).toBe('/tarefas/SPEC-001/TASK-02?aba=evidencias');
  });
});
