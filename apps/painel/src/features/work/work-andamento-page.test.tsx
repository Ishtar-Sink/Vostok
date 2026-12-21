import type { Overview } from '../../shared/api';
import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { overview, projects } from './work-andamento-fixture';
import { WorkPage } from './work-page';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
function mockFetch(handler: (url: string) => Response | Promise<Response>) {
  vi.stubGlobal('fetch', vi.fn((url: string) => Promise.resolve(handler(url))));
}
const serve = (data: Overview = overview, list = projects) => mockFetch((url) => (url.includes('/api/visao') ? json(data) : json({ projects: list })));
const show = (over: Partial<WorkParams> = {}) => render(<WorkPage params={{ ...DEFAULT_WORK_PARAMS, ...over }} version={0} />);
const row = (text: string) => screen.getByText(text).closest('tr') as HTMLElement;
const EMPTY_NOTICE = 'Nenhum item com estes filtros';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  history.replaceState(null, '', '/');
});

describe('Trabalho em andamento na tela', () => {
  it('CB-01: o projeto em andamento sem spec por fazer aparece na Árvore sem o aviso de lista vazia', async () => {
    serve({ ...overview, specs: [], archived: [] }, [projects[1], projects[2]]);
    show();
    await screen.findByText('16 de 16 specs');
    expect(screen.getByText('sem specs')).toBeTruthy();
    expect(screen.queryByText(EMPTY_NOTICE)).toBeNull();
    expect(screen.getByText('0 specs · 0 tarefas')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Em andamento (0)' })).toBeTruthy();
    expect(row('Newsletter').querySelector('[title$="concluídas"]')).toBeNull();
  });

  it('CB-01: na Lista, sem nenhuma spec, o aviso de lista vazia continua', async () => {
    serve({ ...overview, specs: [], archived: [] }, [projects[1], projects[2]]);
    show({ view: 'lista' });
    expect(await screen.findByText(EMPTY_NOTICE)).toBeTruthy();
  });

  it('CT-04: o botão Em andamento e a contagem da página mostram o mesmo número de specs', async () => {
    serve();
    show();
    expect(await screen.findByText('3 specs · 0 tarefas')).toBeTruthy();
    const buttons = within(screen.getByRole('group', { name: 'Estado' })).getAllByRole('button');
    expect(buttons[0].textContent).toBe('Em andamento (3)');
  });

  it('CT-04: sem pausa, o botão Em andamento e a contagem da página mostram 5 specs', async () => {
    serve(overview, projects.map((project) => ({ ...project, paused_at: '', paused_reason: '' })));
    show();
    expect(await screen.findByText('5 specs · 0 tarefas')).toBeTruthy();
    const buttons = within(screen.getByRole('group', { name: 'Estado' })).getAllByRole('button');
    expect(buttons[0].textContent).toBe('Em andamento (5)');
  });

  it('RF-01: a Árvore mostra o selo em andamento e o progresso por specs do projeto', async () => {
    serve();
    show();
    await screen.findByText('Loja virtual');
    expect(within(row('Loja virtual')).getByText('em andamento')).toBeTruthy();
    expect(within(row('Loja virtual')).getByText('8 de 16 specs')).toBeTruthy();
    expect(within(row('Blog')).getByText('16 de 16 specs')).toBeTruthy();
    expect(screen.queryByText('Painel interno')).toBeNull();
  });

  it('CT-12: Todas mostra o selo pausado do projeto pausado e as specs dele', async () => {
    serve();
    show({ state: 'todas' });
    await screen.findByText('Painel interno');
    expect(within(row('Painel interno')).getByText('pausado')).toBeTruthy();
    expect(screen.getAllByText('SPEC-003').length).toBeGreaterThan(0);
    expect(within(row('Site antigo')).getByText('fechado')).toBeTruthy();
  });
});
