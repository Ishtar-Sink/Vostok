import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { acceptEvidence } from '../../../shared/api';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import { EvidenceReview } from './evidence-review';
import { ReviewActions } from './review-actions';

vi.mock('../../../shared/api', async (original) => ({
  ...(await original<typeof import('../../../shared/api')>()),
  acceptEvidence: vi.fn(),
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const ENTRY: EvidenceEntry = {
  name: 'EV-a.txt',
  id: 'EV-01',
  title: 'Testes do quadro passam',
  kind: 'automática',
  kindLabel: 'Log',
  category: 'a-conferir',
  file: { name: 'EV-a.txt', path: 'x/EV-a.txt', size: 100 },
  notes: {},
  review: { name: 'EV-a.txt', kind: 'automática', status: 'a conferir', reason: '', sha256: 'h1' },
};

it('Ctrl+Enter confirma a caixa fora da fila, como as teclas S, R e A', async () => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response('test a ... ok'))));
  vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
  render(<EvidenceReview spec="SPEC-001" task="TASK-02" taskStatus="executed" entries={[ENTRY]} current={ENTRY} onNavigate={vi.fn()} onClose={vi.fn()} />);
  fireEvent.click(screen.getByRole('button', { name: 'Aceitar' }));
  const field = within(screen.getByRole('dialog', { name: 'Aceitar a evidência' })).getByRole('textbox');
  fireEvent.keyDown(field, { key: 'Enter', ctrlKey: true });
  await waitFor(() => expect(acceptEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-02', 'EV-01', 'h1', ''));
});

it.each([
  ['a conferir', 'Aceitar', 'Aceitar a evidência', 'Observação opcional: fica registrada como aval.'],
  ['a conferir', 'Recusar', 'Recusar a evidência', 'Motivo obrigatório: é o que o agente corrige.'],
  ['conferida', 'Retirar conferência', 'Retirar a decisão', 'Motivo obrigatório, fica no registro. A evidência volta para A conferir.'],
] as const)('%s: %s abre a caixa com o texto curto', (status, button, title, description) => {
  const entry = { ...ENTRY, review: { ...ENTRY.review!, status } };
  render(<ReviewActions spec="SPEC-001" task="TASK-02" entry={entry} onDone={vi.fn()} onChanged={vi.fn()} />);
  fireEvent.click(screen.getByRole('button', { name: button }));
  expect(screen.getByRole('dialog', { name: title }).textContent).toContain(description);
});
