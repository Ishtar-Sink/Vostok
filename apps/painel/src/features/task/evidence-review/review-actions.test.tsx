import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { acceptEvidence } from '../../../shared/api';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import { EvidenceReview } from './evidence-review';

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
