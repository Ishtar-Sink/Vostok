import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { SpecsPage } from './specs-page';

const task = (id: string, status: string, over: object = {}) => ({ id, title: `Título ${id}`, status, wave: '1', profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', ...over });
const meta = (id: string, status = 'planned') => ({ id, title: `Spec ${id}`, status, type: 'feature', author: 'ana', created_at: '2026-01-02', updated_at: '2026-01-03', refined_at: '', approved_at: '2026-01-04', adjustments: '' });
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
function mockFetch(handler: (url: string, init?: RequestInit) => Response | Promise<Response>) {
  const fn = vi.fn((url: string, init?: RequestInit) => Promise.resolve(handler(url, init)));
  vi.stubGlobal('fetch', fn);
  return fn;
}
beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function showModal() { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close() { this.removeAttribute('open'); };
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); });

const overview = (over: object = {}) => ({
  project: 'p',
  specs: [{ meta: meta('SPEC-001'), plan: false, plan_outdated: false, tasks: [task('TASK-01', 'done'), task('TASK-02', 'pending')] }],
  archived: [{ meta: meta('SPEC-000', 'archived'), tasks_total: 3 }],
  ...over,
});

describe('SpecsPage', () => {

  it('lists the open specs first and filters the archived ones', async () => {
    mockFetch(() => json(overview()));
    render(<SpecsPage version={0} />);
    expect(await screen.findByText('Spec SPEC-001')).toBeTruthy();
    expect(screen.queryByText('Spec SPEC-000')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: /^Arquivadas/ }));
    expect(screen.getByText('Spec SPEC-000')).toBeTruthy();
    expect(screen.queryByText('Spec SPEC-001')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: /^Todas/ }));
    expect(screen.getByText('Spec SPEC-000')).toBeTruthy();
    expect(screen.getByText('Spec SPEC-001')).toBeTruthy();
  });

  it('separa as canceladas das arquivadas', async () => {
    mockFetch(() =>
      json(
        overview({
          archived: [
            { meta: meta('SPEC-000', 'archived'), tasks_total: 3, tasks_done: 3 },
            { meta: meta('SPEC-009', 'cancelled'), tasks_total: 2, tasks_done: 1 },
          ],
        }),
      ),
    );
    render(<SpecsPage version={0} />);
    await screen.findByText('Spec SPEC-001');
    fireEvent.click(screen.getByRole('button', { name: /^Arquivadas/ }));
    expect(screen.getByText('Spec SPEC-000')).toBeTruthy();
    expect(screen.queryByText('Spec SPEC-009')).toBeNull();
    const cancelled = screen.getByRole('button', { name: /^Canceladas/ });
    expect(cancelled.textContent).toBe('Canceladas (1)');
    fireEvent.click(cancelled);
    expect(screen.getByText('Spec SPEC-009')).toBeTruthy();
    expect(screen.queryByText('Spec SPEC-000')).toBeNull();
    expect(screen.getByText('cancelada')).toBeTruthy();
    expect(screen.getByTitle('1 de 2 concluídas')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /^Todas/ }));
    expect(screen.getByText('Spec SPEC-000')).toBeTruthy();
    expect(screen.getByText('Spec SPEC-009')).toBeTruthy();
  });

  it('shows the empty state when no spec matches the filter', async () => {
    mockFetch(() => json(overview({ specs: [], archived: [] })));
    render(<SpecsPage version={0} />);
    expect(await screen.findByText('Nenhuma spec aqui')).toBeTruthy();
  });

  it('shows the error state and retries', async () => {
    const fetchMock = mockFetch(() => new Response('x', { status: 500 }));
    render(<SpecsPage version={0} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Tentar de novo' }));
    await waitFor(() => expect(fetchMock.mock.calls.length).toBeGreaterThan(1));
  });

  it('mostra o projeto de cada spec filha', async () => {
    const second = { meta: { ...meta('SPEC-002'), parent: '' }, plan: false, plan_outdated: false, tasks: [task('TASK-01', 'done')] };
    const first = { meta: { ...meta('SPEC-001'), parent: 'PRJ-001' }, plan: false, plan_outdated: false, tasks: [task('TASK-01', 'done')] };
    mockFetch(() => json(overview({ specs: [first, second], archived: [] })));
    render(<SpecsPage version={0} />);
    await screen.findByText('Spec SPEC-001');
    expect(screen.getByRole('columnheader', { name: 'Pai' })).toBeTruthy();
    const link = screen.getByRole('link', { name: 'PRJ-001' });
    expect(link.getAttribute('href')).toBe('/projetos/PRJ-001');
    const rows = screen.getAllByRole('row');
    expect(rows.find((row) => row.textContent?.includes('SPEC-001'))?.textContent).toContain('PRJ-001');
    expect(rows.find((row) => row.textContent?.includes('SPEC-002'))?.textContent).toContain('—');
  });

  it('não oferece Nova spec', async () => {
    mockFetch(() => json(overview()));
    render(<SpecsPage version={0} />);
    await screen.findByText('Spec SPEC-001');
    expect(screen.queryByRole('button', { name: 'Nova spec' })).toBeNull();
    expect(within(screen.getByRole('group', { name: 'Estado' })).getAllByRole('button').map((item) => item.textContent?.replace(/\s*\(\d+\)$/, ''))).toEqual(['Ativas', 'Arquivadas', 'Canceladas', 'Todas']);
  });

  it('conta o progresso sem as canceladas', async () => {
    const specs = [{ meta: meta('SPEC-001'), plan: false, plan_outdated: false, tasks: [task('TASK-01', 'done'), task('TASK-02', 'cancelled'), task('TASK-03', 'pending')] }];
    mockFetch(() => json(overview({ specs })));
    render(<SpecsPage version={0} />);
    await screen.findByText('Spec SPEC-001');
    expect(screen.getByTitle('1 de 2 concluídas')).toBeTruthy();
  });

  it('a lista mostra Nível, ID, Título, Pai, Progresso e Status', async () => {
    mockFetch(() => json(overview()));
    render(<SpecsPage version={0} />);
    await screen.findByText('Spec SPEC-001');
    expect(screen.getAllByRole('columnheader').map((item) => item.textContent)).toEqual(['Nível', 'ID', 'Título', 'Pai', 'Progresso', 'Status']);
  });

  it('cada linha tem o chip do tipo', async () => {
    mockFetch(() => json(overview()));
    render(<SpecsPage version={0} />);
    await screen.findByText('Spec SPEC-001');
    const specRow = screen.getAllByRole('row').find((row) => row.textContent?.includes('Spec SPEC-001'));
    const taskRow = screen.getAllByRole('row').find((row) => row.textContent?.includes('Título TASK-01'));
    expect(within(specRow as HTMLElement).getByText('Spec')).toBeTruthy();
    expect(within(taskRow as HTMLElement).getByText('Tarefa')).toBeTruthy();
  });

  it('o pai da tarefa é a spec', async () => {
    mockFetch(() => json(overview()));
    render(<SpecsPage version={0} />);
    await screen.findByText('Spec SPEC-001');
    const taskRow = screen.getAllByRole('row').find((row) => row.textContent?.includes('Título TASK-01')) as HTMLElement;
    const cells = within(taskRow).getAllByRole('cell');
    expect(cells[3].textContent).toBe('SPEC-001');
  });
});
