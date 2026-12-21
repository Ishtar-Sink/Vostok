import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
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
const pick = async (name: string) => fireEvent.click(await screen.findByRole('tab', { name }));
afterEach(() => { cleanup(); vi.unstubAllGlobals(); history.replaceState(null, '', '/'); });

describe('ProjectPage', () => {
  it('mostra a ordem das specs por onda', async () => {
    open();
    await pick('Documento');
    const list = screen.getByRole('list', { name: 'Ordem das specs' });
    expect(within(list).getByText('Onda 1')).toBeTruthy();
    expect(within(list).getByText('Onda 2')).toBeTruthy();
    expect(within(list).getByRole('link', { name: /SPEC-101/ }).getAttribute('href')).toBe('/specs/SPEC-101');
    expect(within(list).getByText(/P-04/)).toBeTruthy();
    expect(within(list).getByText('sem spec criada')).toBeTruthy();
  });

  it('mostra as pendências e o vazio delas', async () => {
    open();
    await pick('Pendências (1)');
    expect(screen.getByText('PRJ-001: Definir o meio de pagamento')).toBeTruthy();
    cleanup();
    open({ pendencies: [] });
    await pick('Pendências');
    expect(screen.getByText('Nenhuma pendência aberta.')).toBeTruthy();
  });

  it('mostra o aval ativo, o revogado e a falta dele', async () => {
    open();
    await pick('Condução e aval');
    expect(screen.getByText('Aval até implemented')).toBeTruthy();
    expect(screen.getByText(/desde clear/)).toBeTruthy();
    cleanup();
    open({ autonomy: { ...detail().autonomy, revogado: '2026-12-06T10:00:00Z' } });
    await pick('Condução e aval');
    expect(screen.getByText('Aval revogado')).toBeTruthy();
    cleanup();
    open({ autonomy: null });
    await pick('Condução e aval');
    expect(screen.getByText('Sem aval do projeto.')).toBeTruthy();
  });

  it('mostra as voltas', async () => {
    open({ loops: [loop] });
    await pick('Condução e aval');
    expect(screen.getByText('Voltas detectadas')).toBeTruthy();
    expect(screen.getByText('Freio')).toBeTruthy();
  });

  it('mostra as canceladas com o motivo', async () => {
    open({ cancelled: [{ id: 'SPEC-104', title: 'Cupons', reason: 'o cliente desistiu' }] });
    const list = await screen.findByRole('list', { name: 'Canceladas' });
    expect(within(list).getByRole('link', { name: /SPEC-104/ }).getAttribute('href')).toBe('/specs/SPEC-104');
    expect(within(list).getByText(/o cliente desistiu/)).toBeTruthy();
  });

  it('esconde as canceladas sem nenhuma', async () => {
    open({ cancelled: [] });
    expect(await screen.findByRole('heading', { name: 'Loja' })).toBeTruthy();
    expect(screen.queryByRole('heading', { name: 'Canceladas' })).toBeNull();
  });

  it('mostra o vazio das filhas', async () => {
    open({ children: [], by_status: [], tasks_done: 0, tasks_total: 0, waves: [], pendencies: [] });
    expect(await screen.findByText('Nenhuma spec filha ainda')).toBeTruthy();
    expect(screen.queryByRole('list', { name: 'Specs filhas' })).toBeNull();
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

  it('o cabeçalho traz o resumo do brief', async () => {
    open();
    expect(await screen.findByText('Vender pela internet.')).toBeTruthy();
  });

  it('a aba Specs agrupa por onda, com o progresso e as canceladas com o motivo', async () => {
    open({
      children: [
        { id: 'SPEC-101', title: 'Catálogo', status: 'refined', tasks_done: 1, tasks_total: 2 },
        { id: 'SPEC-102', title: 'Carrinho', status: 'draft', tasks_done: 0, tasks_total: 0 },
      ],
      cancelled: [{ id: 'SPEC-104', title: 'Cupons', reason: 'o cliente desistiu' }],
    });
    await screen.findByRole('list', { name: 'Specs da onda 1' });
    expect(screen.getAllByRole('heading', { level: 3 }).map((item) => item.textContent)).toEqual(['Onda 1', 'Sem onda', 'Canceladas']);
    expect(within(screen.getByRole('list', { name: 'Specs da onda 1' })).getByRole('link', { name: /SPEC-101/ }).textContent).toContain('SPEC-101 · 1 de 2');
    expect(within(screen.getByRole('list', { name: 'Specs sem onda' })).getByRole('link', { name: /SPEC-102/ })).toBeTruthy();
    expect(within(screen.getByRole('list', { name: 'Canceladas' })).getByText(/o cliente desistiu/)).toBeTruthy();
  });

  it('a aba Documento traz o brief inteiro e a ordem das specs', async () => {
    open();
    await pick('Documento');
    expect(screen.getByRole('heading', { name: 'Brief' })).toBeTruthy();
    expect(screen.getByRole('heading', { name: /Ordem das specs/ })).toBeTruthy();
    expect(screen.getByRole('list', { name: 'Ordem das specs' })).toBeTruthy();
  });

  it('a aba Pendências lista as pendências', async () => {
    open();
    await pick('Pendências (1)');
    expect(await screen.findByText('PRJ-001: Definir o meio de pagamento')).toBeTruthy();
  });

  it('a aba Condução e aval traz o aval e as voltas', async () => {
    open({ loops: [loop] });
    await pick('Condução e aval');
    expect(await screen.findByText(/Aval até implemented/)).toBeTruthy();
    expect(screen.getAllByText(/Voltas detectadas/).length).toBeGreaterThan(0);
  });

  it('a aba Dados traz Criado, Pesquisa e Arquivo', async () => {
    open();
    await pick('Dados');
    for (const term of ['Criado', 'Pesquisa', 'Arquivo']) expect(await screen.findByText(term, { selector: 'dt' })).toBeTruthy();
    const arquivo = screen.getByText('Arquivo', { selector: 'dt' }).nextElementSibling;
    expect(arquivo?.textContent).toBe('vostok/work/projects/PRJ-001');
  });

  const pausedMeta = { ...detail().meta, paused_at: '2026-12-21T19:30:00Z', paused_reason: 'prioridade mudou' };
  const headerOf = async () => within((await screen.findByRole('heading', { level: 1, name: 'Loja' })).closest('header') as HTMLElement);

  it('RF-01: o cabeçalho do projeto sem pausa mostra o selo em andamento', async () => {
    open();
    const header = await headerOf();
    expect(header.getByText('em andamento')).toBeTruthy();
    expect(header.queryByText('liberado')).toBeNull();
  });

  it('CT-12: o cabeçalho e a faixa do projeto pausado mostram pausado e o motivo', async () => {
    open({ meta: { ...pausedMeta, status: 'approved' }, autonomy: null });
    const header = await headerOf();
    expect(header.getByText('pausado')).toBeTruthy();
    expect(header.queryByText('em andamento')).toBeNull();
    expect(screen.getByRole('region', { name: 'O essencial' }).textContent).toContain('pausado: prioridade mudou');
  });

  it('CB-07: o cabeçalho do projeto fechado com pausa gravada mostra fechado', async () => {
    open({ meta: { ...pausedMeta, status: 'closed' }, autonomy: null });
    const header = await headerOf();
    expect(header.getByText('fechado')).toBeTruthy();
    expect(header.queryByText('pausado')).toBeNull();
  });
});
