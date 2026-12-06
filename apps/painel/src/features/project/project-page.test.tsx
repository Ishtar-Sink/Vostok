import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/preact';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ProjectPage } from './project-page';

const detail = (over: object = {}) => ({
  meta: { id: 'PRJ-001', title: 'Loja', status: 'clear', created_at: '2026-12-05T19:00:00Z', research: 'informados', research_reason: '' },
  path: 'vostok/work/projects/PRJ-001',
  archived: false,
  brief: '# PRJ-001: Loja\n\n## Objetivo\n\nVender pela internet.',
  children: [
    { id: 'SPEC-101', title: 'Catálogo', status: 'refined', tasks_done: 1, tasks_total: 2 },
    { id: 'SPEC-102', title: 'Carrinho', status: 'draft', tasks_done: 0, tasks_total: 0 },
  ],
  by_status: [{ status: 'draft', count: 1 }, { status: 'refined', count: 1 }],
  tasks_done: 1,
  tasks_total: 2,
  waves: [
    { wave: 1, specs: [{ proposed: 'P-01', title: 'Catálogo', spec: 'SPEC-101', status: 'refined' }] },
    { wave: 2, specs: [{ proposed: 'P-04', title: 'Relatórios', spec: '', status: '' }] },
  ],
  pendencies: ['PRJ-001: Definir o meio de pagamento'],
  loops: [],
  autonomy: { desde: 'clear', ate: 'implemented', motivo: 'conduzir a loja', data: '2026-12-05T20:00:00Z', correlation_hash: 'abc', children_hash: 'def', revogado: '' },
  cancelled: [],
  ...over,
});
const loop = { number: 1, date: '2026-12-05T20:00:00Z', signal: 'validacao-recusada', target: 'PRJ-001', task: null, signature: '3f2a9c1b7d4e', count: 3, limit: 2, brake: true };
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
function mockFetch(handler: (url: string, init?: RequestInit) => Response | Promise<Response>) {
  const fn = vi.fn((url: string, init?: RequestInit) => Promise.resolve(handler(url, init)));
  vi.stubGlobal('fetch', fn);
  return fn;
}
function open(over: object = {}) {
  mockFetch(() => json(detail(over)));
  render(<ProjectPage id="PRJ-001" version={0} />);
}
afterEach(() => { cleanup(); vi.unstubAllGlobals(); });

describe('ProjectPage', () => {
  it('mostra o brief, as filhas e o andamento', async () => {
    open();
    expect(await screen.findByRole('heading', { name: 'Loja' })).toBeTruthy();
    expect(screen.getByText('liberado')).toBeTruthy();
    expect(screen.getByText('Vender pela internet.')).toBeTruthy();
    const table = screen.getByRole('table', { name: 'Specs filhas' });
    expect(within(table).getByRole('link', { name: /Catálogo/ }).getAttribute('href')).toBe('/specs/SPEC-101');
    expect(within(table).getByText('refinada')).toBeTruthy();
    expect(within(table).getByTitle('1 de 2 concluídas')).toBeTruthy();
    expect(screen.getByText('1 rascunho · 1 refinada')).toBeTruthy();
  });

  it('mostra a ordem das specs por onda', async () => {
    open();
    const list = await screen.findByRole('list', { name: 'Ordem das specs' });
    expect(within(list).getByText('Onda 1')).toBeTruthy();
    expect(within(list).getByText('Onda 2')).toBeTruthy();
    expect(within(list).getByRole('link', { name: /SPEC-101/ }).getAttribute('href')).toBe('/specs/SPEC-101');
    expect(within(list).getByText(/P-04/)).toBeTruthy();
    expect(within(list).getByText('sem spec criada')).toBeTruthy();
  });

  it('mostra as pendências e o vazio delas', async () => {
    open();
    expect(await screen.findByText('PRJ-001: Definir o meio de pagamento')).toBeTruthy();
    cleanup();
    open({ pendencies: [] });
    expect(await screen.findByText('Nenhuma pendência aberta.')).toBeTruthy();
  });

  it('mostra o aval ativo, o revogado e a falta dele', async () => {
    open();
    expect(await screen.findByText('Aval até implemented')).toBeTruthy();
    expect(screen.getByText(/desde clear/)).toBeTruthy();
    cleanup();
    open({ autonomy: { ...detail().autonomy, revogado: '2026-12-06T10:00:00Z' } });
    expect(await screen.findByText('Aval revogado')).toBeTruthy();
    cleanup();
    open({ autonomy: null });
    expect(await screen.findByText('Sem aval do projeto.')).toBeTruthy();
  });

  it('mostra as voltas', async () => {
    open({ loops: [loop] });
    expect(await screen.findByText('Voltas detectadas')).toBeTruthy();
    expect(screen.getByText('Freio')).toBeTruthy();
  });

  it('mostra as canceladas com o motivo', async () => {
    open({ cancelled: [{ id: 'SPEC-104', title: 'Cupons', reason: 'o cliente desistiu' }] });
    expect(await screen.findByRole('heading', { name: 'Canceladas' })).toBeTruthy();
    const table = screen.getByRole('table', { name: 'Canceladas' });
    expect(within(table).getByText('Motivo')).toBeTruthy();
    expect(within(table).getByRole('link', { name: /SPEC-104/ }).getAttribute('href')).toBe('/specs/SPEC-104');
    expect(within(table).getByText('o cliente desistiu')).toBeTruthy();
  });

  it('esconde as canceladas sem nenhuma', async () => {
    open({ cancelled: [] });
    expect(await screen.findByRole('heading', { name: 'Loja' })).toBeTruthy();
    expect(screen.queryByRole('heading', { name: 'Canceladas' })).toBeNull();
  });

  it('mostra o vazio das filhas', async () => {
    open({ children: [], by_status: [], tasks_done: 0, tasks_total: 0, waves: [] });
    expect(await screen.findByText('Nenhuma spec filha ainda.')).toBeTruthy();
  });

  it('mostra o projeto não encontrado', async () => {
    mockFetch(() => new Response('x', { status: 404 }));
    render(<ProjectPage id="PRJ-009" version={0} />);
    expect(await screen.findByText('Projeto não encontrado')).toBeTruthy();
  });

  it('mostra o erro e tenta de novo', async () => {
    let calls = 0;
    const fetchMock = mockFetch(() => (calls++ === 0 ? new Response('x', { status: 500 }) : json(detail())));
    render(<ProjectPage id="PRJ-001" version={0} />);
    expect(await screen.findByText('Não foi possível ler o projeto')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Tentar de novo' }));
    await waitFor(() => expect(fetchMock.mock.calls.length).toBeGreaterThan(1));
    expect(await screen.findByRole('heading', { name: 'Loja' })).toBeTruthy();
  });
});
