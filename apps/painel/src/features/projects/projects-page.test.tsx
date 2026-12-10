import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ProjectsPage } from './projects-page';

const project = (id: string, title: string, over: object = {}) => ({
  id,
  title,
  status: 'approved',
  created_at: '2026-12-05T19:00:00Z',
  archived: false,
  specs_total: 2,
  by_status: [{ status: 'draft', count: 1 }, { status: 'refined', count: 1 }],
  tasks_done: 1,
  tasks_total: 2,
  ...over,
});
const list = (projects: object[]) => ({ projects });
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
function mockFetch(handler: (url: string, init?: RequestInit) => Response | Promise<Response>) {
  const fn = vi.fn((url: string, init?: RequestInit) => Promise.resolve(handler(url, init)));
  vi.stubGlobal('fetch', fn);
  return fn;
}
afterEach(() => { cleanup(); vi.unstubAllGlobals(); });

describe('ProjectsPage', () => {
  it('lista os projetos abertos com o andamento', async () => {
    mockFetch(() => json(list([project('PRJ-001', 'Loja', { status: 'clear' }), project('PRJ-002', 'Blog', { specs_total: 0, by_status: [], tasks_done: 0, tasks_total: 0 })])));
    render(<ProjectsPage version={0} />);
    expect(await screen.findByText('Loja')).toBeTruthy();
    expect(screen.getByText('Blog')).toBeTruthy();
    expect(screen.getByText('liberado')).toBeTruthy();
    expect(screen.getByText('aprovado')).toBeTruthy();
    expect(screen.getByText('1 rascunho · 1 refinada')).toBeTruthy();
    expect(screen.getByTitle('1 de 2 concluídas')).toBeTruthy();
    expect(screen.getByRole('link', { name: /Loja/ }).getAttribute('href')).toBe('/projetos/PRJ-001');
  });

  it('filtra os arquivados', async () => {
    mockFetch(() => json(list([project('PRJ-001', 'Loja'), project('PRJ-002', 'Blog', { status: 'archived', archived: true })])));
    render(<ProjectsPage version={0} />);
    expect(await screen.findByText('Loja')).toBeTruthy();
    expect(screen.queryByText('Blog')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: /^Arquivadas/ }));
    expect(screen.getByText('Blog')).toBeTruthy();
    expect(screen.queryByText('Loja')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: /^Todas/ }));
    expect(screen.getByText('Blog')).toBeTruthy();
    expect(screen.getByText('Loja')).toBeTruthy();
    expect(within(screen.getByRole('group', { name: 'Estado' })).getAllByRole('button').map((item) => item.textContent)).toEqual(['Ativas (1)', 'Arquivadas (1)', 'Todas (2)']);
  });

  it('conta e mostra as specs arquivadas no filtro Arquivadas', async () => {
    const meta = (id: string, title: string, status: string, parent?: string) => ({ id, title, status, type: 'feature', updated_at: '2026-12-01', ...(parent ? { parent } : {}) });
    const overview = {
      project: 'p',
      specs: [{ meta: meta('SPEC-010', 'Aberta', 'planned'), tasks: [] }],
      archived: [
        { meta: meta('SPEC-001', 'Velha', 'archived'), tasks_total: 2 },
        { meta: meta('SPEC-002', 'Antiga', 'archived'), tasks_total: 1 },
        { meta: meta('SPEC-003', 'Desistida', 'cancelled'), tasks_total: 0 },
      ],
    };
    mockFetch((url) => (url.includes('/api/visao') ? json(overview) : json(list([project('PRJ-001', 'Loja')]))));
    render(<ProjectsPage version={0} />);
    expect(await screen.findByText('Loja')).toBeTruthy();
    const chips = () => within(screen.getByRole('group', { name: 'Estado' })).getAllByRole('button').map((item) => item.textContent);
    expect(chips()).toEqual(['Ativas (2)', 'Arquivadas (2)', 'Todas (5)']);
    fireEvent.click(screen.getByRole('button', { name: /^Arquivadas/ }));
    expect(screen.getByText('Velha')).toBeTruthy();
    expect(screen.getByText('Antiga')).toBeTruthy();
    expect(screen.queryByText('Desistida')).toBeNull();
    expect(screen.queryByText('Aberta')).toBeNull();
  });

  it('mostra o vazio sem projetos', async () => {
    mockFetch(() => json({ projects: [] }));
    render(<ProjectsPage version={0} />);
    expect(await screen.findByText('Nenhum projeto aqui')).toBeTruthy();
  });

  it('mostra o erro e tenta de novo', async () => {
    let calls = 0;
    const fetchMock = mockFetch(() => (calls++ === 0 ? new Response('x', { status: 500 }) : json(list([project('PRJ-001', 'Loja')]))));
    render(<ProjectsPage version={0} />);
    expect(await screen.findByText('Não foi possível ler o harness')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Tentar de novo' }));
    await waitFor(() => expect(fetchMock.mock.calls.length).toBeGreaterThan(1));
    expect(await screen.findByText('Loja')).toBeTruthy();
  });

  it('mostra um traço quando o projeto não tem specs', async () => {
    mockFetch(() => json(list([project('PRJ-002', 'Blog', { specs_total: 0, by_status: [] })])));
    render(<ProjectsPage version={0} />);
    await screen.findByText('Blog');
    expect(screen.getAllByText('—').length).toBeGreaterThan(0);
  });

  it('a árvore mostra Item, Título, Status e Progresso', async () => {
    mockFetch(() => json(list([project('PRJ-001', 'Loja')])));
    render(<ProjectsPage version={0} />);
    await screen.findByText('Loja');
    expect(screen.getAllByRole('columnheader').map((item) => item.textContent)).toEqual(['Item', 'Título', 'Status', 'Progresso']);
  });

  it('o item tem o chip do tipo e o ID', async () => {
    mockFetch(() => json(list([project('PRJ-001', 'Loja')])));
    render(<ProjectsPage version={0} />);
    await screen.findByText('Loja');
    const cell = screen.getByText('PRJ-001').closest('td');
    expect(within(cell as HTMLElement).getByText('Projeto')).toBeTruthy();
  });

  it('abrir o projeto mostra as specs filhas', async () => {
    const spec = { meta: { id: 'SPEC-001', title: 'Carrinho', status: 'planned', type: 'feature', author: 'a', created_at: '', updated_at: '2026-12-01T10:00:00Z', refined_at: '', approved_at: '', adjustments: '', parent: 'PRJ-001' }, plan: true, plan_outdated: false, tasks: [] };
    mockFetch((url) => (url.includes('/api/visao') ? json({ project: 'p', specs: [spec], archived: [] }) : json(list([project('PRJ-001', 'Loja')]))));
    render(<ProjectsPage version={0} />);
    await screen.findByText('Loja');
    expect(screen.queryByText('SPEC-001')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Abrir os filhos de PRJ-001' }));
    expect(screen.getByText('SPEC-001')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Fechar os filhos de PRJ-001' }));
    expect(screen.queryByText('SPEC-001')).toBeNull();
  });
});
