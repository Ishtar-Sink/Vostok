import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { TaskPage } from './task-page';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
const quickDetail = (state: object = {}, over: object = {}) => ({
  spec: null,
  state: { id: 'QT-001', kind: 'quick', title: 'Corrigir rótulo', description: 'Descrição', status: 'in_progress', profile: 'padrao', persona: 'dev', depends_on: '', attempts: '0', tests_result: '', regression_result: '', evidence_result: '', ...state },
  files: { executivo: '## Resumo\nTexto executivo.', tecnico: '## T\nTexto técnico.', criterios: '## C\n- [ ] item' },
  evidence: [],
  ...over,
});

const wave = ['TASK-01', 'TASK-02'].map((id) => ({ id, title: id, status: 'done', wave: '1', profile: '', covers: '' }));
const specDetail = { meta: { id: 'SPEC-001', title: 'Spec', status: 'planned' }, path: 'p', plan: true, markdown: '# S\n', tasks: wave };

function mockFetch(detail: unknown) {
  const fetchMock = vi.fn((url: string) => {
    if (url === '/api/specs/SPEC-001') return Promise.resolve(json(specDetail));
    return Promise.resolve(url.startsWith('/api/tarefas/') ? json(detail) : json({ erro: 'não encontrada' }, 404));
  });
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

async function open() {
  render(<TaskPage spec={null} task="QT-001" version={0} />);
  await screen.findByText('Texto executivo.');
}

const linksTo = (prefix: string) => [...document.querySelectorAll('a')].filter((link) => link.getAttribute('href')?.startsWith(prefix));

beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function showModal() { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close() { this.removeAttribute('open'); };
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
});
beforeEach(() => { history.replaceState(null, '', '/tarefas/QT-001'); });
afterEach(() => { cleanup(); vi.unstubAllGlobals(); history.replaceState(null, '', '/'); });

describe('página da tarefa avulsa', () => {
  it('abre a avulsa sem o vínculo de spec', async () => {
    const fetchMock = mockFetch(quickDetail());
    await open();
    const urls = fetchMock.mock.calls.map(([url]) => url);
    expect(urls).toContain('/api/tarefas/QT-001');
    expect(urls.filter((url) => url.startsWith('/api/specs/'))).toEqual([]);
    expect(linksTo('/specs/')).toEqual([]);
    cleanup();
    const view = render(<TaskPage spec="SPEC-001" task="TASK-01" version={0} />);
    await screen.findByRole('navigation', { name: 'Tarefas da onda' });
    view.rerender(<TaskPage spec={null} task="QT-001" version={0} />);
    expect(screen.queryByRole('navigation', { name: 'Tarefas da onda' })).toBeNull();
  });

  it('liga a promovida à spec', async () => {
    mockFetch(quickDetail({ status: 'promoted', promoted_to: 'SPEC-002' }));
    await open();
    expect(screen.getByText(/Promovida para/)).toBeTruthy();
    expect(screen.getByRole('link', { name: 'SPEC-002' }).getAttribute('href')).toBe('/specs/SPEC-002');
    expect(screen.getByText('Tarefa promovida')).toBeTruthy();
  });

  it('abre a evidência da avulsa no visor, sem ir à fila', async () => {
    const reviews = [{ id: 'EV-01', name: 'a.txt', kind: 'automática', status: 'a conferir', reason: '' }];
    mockFetch(quickDetail({ status: 'awaiting_review' }, { reviews, evidence: [{ name: 'a.txt', path: 'x/a.txt', size: 1 }] }));
    render(<TaskPage spec={null} task="QT-001" version={0} />);
    fireEvent.click(await screen.findByRole('tab', { name: 'Evidências (1)' }));
    expect(screen.getByRole('button', { name: 'Conferir 1 evidência' })).toBeTruthy();
    expect(linksTo('/conferir')).toEqual([]);
    fireEvent.click(await screen.findByRole('button', { name: /a\.txt/ }));
    expect(await screen.findByRole('dialog')).toBeTruthy();
    expect(location.pathname).toBe('/tarefas/QT-001');
  });
});
