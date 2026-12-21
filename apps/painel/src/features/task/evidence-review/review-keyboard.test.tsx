import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import { ReviewViewer } from './review-viewer';

const LOG = '$ cmd\n# data: 2026-11-11T12:00:00Z\n# commit: 5a43c5a\n# código de saída: 0\ntest a ... ok';

const RICH: EvidenceEntry = {
  name: 'saida.txt',
  id: 'EV-01',
  title: 'Testes do quadro passam',
  kind: 'automática',
  kindLabel: 'Log',
  category: 'a-conferir',
  file: { name: 'saida.txt', path: 'x/saida.txt', size: 100 },
  notes: { objective: 'Mostrar.', done: 'Feito.', covers: 'RF-35', must: ['A tela abre.', 'O título aparece.'], failsIf: 'Some.', edges: 'Borda.' },
  review: { name: 'saida.txt', kind: 'automática', status: 'a conferir', reason: '', sha256: 'h1', command: 'pnpm exec vitest run' },
};

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function open() {
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response(LOG))));
  return render(
    <ReviewViewer spec="SPEC-001" task="TASK-02" taskStatus="executed" entries={[RICH]} current={RICH} onNavigate={vi.fn()} onClose={vi.fn()} />,
  );
}

async function focusFirstOk(user: ReturnType<typeof userEvent.setup>) {
  const first = screen.getAllByRole('button', { name: 'Ok' })[0];
  for (let guard = 0; guard < 40 && document.activeElement !== first; guard += 1) await user.tab();
  return first;
}

describe('marcas só pelo teclado', () => {
  it('só pelo teclado: Tab chega aos botões de marca e Enter marca o item', async () => {
    const user = userEvent.setup();
    open();
    const first = await focusFirstOk(user);
    expect(document.activeElement).toBe(first);
    await user.keyboard('{Enter}');
    expect(first.getAttribute('aria-pressed')).toBe('true');
  });

  it('Espaço marca e desmarca o item pelo teclado', async () => {
    const user = userEvent.setup();
    open();
    const first = await focusFirstOk(user);
    await user.keyboard(' ');
    expect(first.getAttribute('aria-pressed')).toBe('true');
    await user.keyboard(' ');
    expect(first.getAttribute('aria-pressed')).toBe('false');
  });

  it('o aceite desligado explica o motivo em região de status', () => {
    open();
    const hint = screen.getByText('Marque os itens 1, 2 para aceitar.');
    expect(hint.getAttribute('role')).toBe('status');
    const accept = screen.getByRole('button', { name: 'Aceitar' });
    expect(accept.getAttribute('aria-describedby')).toBe(hint.id);
    expect(hint.id).not.toBe('');
  });

  it('o painel de decisão não tem violações no axe', async () => {
    const { container } = open();
    expect(screen.getByRole('list', { name: 'Deve acontecer' })).toBeTruthy();
    const results = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations).toEqual([]);
  });
});
