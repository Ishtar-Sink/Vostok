import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/preact';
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
    fireEvent.click(screen.getByRole('button', { name: /Arquivados/ }));
    expect(screen.getByText('Blog')).toBeTruthy();
    expect(screen.queryByText('Loja')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: /Todos/ }));
    expect(screen.getByText('Blog')).toBeTruthy();
    expect(screen.getByText('Loja')).toBeTruthy();
    expect(screen.getAllByRole('button').map((b) => b.textContent?.replace(/\s*\d+$/, '').trim())).toEqual(['Abertos', 'Arquivados', 'Todos']);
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
});
