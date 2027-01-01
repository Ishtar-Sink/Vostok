import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { EXTENSION_PLAN, PLAN, PLAN_WITHOUT_STORIES, STORIES } from '../story/story-fixture';
import { SpecPage } from './spec-page';

const task = (id: string, status: string, over: object = {}) => ({ id, title: `Título ${id}`, status, wave: '1', profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', ...over });
const meta = { id: 'SPEC-001', title: 'Relatórios', status: 'planned', type: 'feature', author: 'ana', created_at: '2026-01-02', updated_at: '2026-01-03', refined_at: '', approved_at: '2026-01-04', adjustments: '' };
const TASKS = [
  task('TASK-03', 'in_progress', { wave: '2', story: 'STO-02' }),
  task('TASK-01', 'done', { story: 'STO-01' }),
  task('TASK-02', 'done', { story: 'STO-01' }),
  task('TASK-09', 'approved', { wave: '3' }),
];
const detail = (over: object = {}) => ({ meta, path: 'p.md', plan: false, plan_outdated: false, markdown: '# T\n\n## Objetivo\nTexto.\n', tasks: TASKS, ...over });
const json = (body: unknown) => new Response(JSON.stringify(body), { status: 200 });

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); history.replaceState(null, '', '/'); });

/** Abre a spec; com `plan`, a API também responde o plano. */
function open(spec: object, plan?: string) {
  const fetcher = vi.fn((url: string) => Promise.resolve(url.startsWith('/api/planos') ? json({ id: 'SPEC-001', path: 'p.md', markdown: plan }) : json(spec)));
  vi.stubGlobal('fetch', fetcher);
  render(<SpecPage id="SPEC-001" view="documento" version={0} />);
  return () => fetcher.mock.calls.map(([url]) => url);
}
const pick = async (name: string) => { fireEvent.click(await screen.findByRole('tab', { name })); };
const storyTitles = async () => {
  const map = await screen.findByRole('list', { name: 'Histórias em ordem de valor' });
  return within(map).getAllByRole('heading').map((title) => title.textContent);
};
const groupNames = async () => {
  const table = await screen.findByRole('table', { name: 'Tarefas da spec' });
  return within(table).getAllByRole('button').map((button) => button.getAttribute('aria-label'));
};

describe('a aba Plano com histórias', () => {
  it('antes da aprovação a aba Plano mostra o mapa proposto e o resto do plano', async () => {
    open(detail({ plan: true, tasks: [] }), PLAN);
    await pick('Plano');
    expect(await storyTitles()).toEqual(['Exportar o relatório', 'Agendar a exportação']);
    expect(screen.getByText('proposta do plano')).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Visão geral' })).toBeTruthy();
    expect(screen.queryByRole('heading', { name: 'Histórias' })).toBeNull();
  });

  it('depois da aprovação a aba Plano mostra o mapa das histórias criadas', async () => {
    const urls = open(detail({ stories: STORIES }));
    await pick('Plano');
    expect(await storyTitles()).toEqual(['Exportar o relatório', 'Agendar a exportação']);
    expect(screen.getByText('aprovado com o plano')).toBeTruthy();
    expect(urls().filter((url) => url.startsWith('/api/planos'))).toEqual([]);
  });

  it('no plano de extensão o mapa junta as histórias criadas e as propostas', async () => {
    open(detail({ plan: true, stories: STORIES }), EXTENSION_PLAN);
    await pick('Plano');
    expect(await storyTitles()).toEqual(['Exportar o relatório', 'Agendar a exportação', 'Enviar por e-mail']);
    expect(screen.getByText('histórias criadas e propostas')).toBeTruthy();
  });

  it('plano sem a seção Histórias fica como hoje', async () => {
    open(detail({ plan: true, tasks: [] }), PLAN_WITHOUT_STORIES);
    await pick('Plano');
    expect(await screen.findByRole('heading', { name: 'Visão geral' })).toBeTruthy();
    expect(screen.queryByText('Mapa de histórias')).toBeNull();
  });
});

describe('as tarefas da spec com histórias', () => {
  it('as tarefas da spec ficam agrupadas por história, na ordem do mapa', async () => {
    open(detail({ stories: STORIES }));
    expect(await groupNames()).toEqual([
      'História STO-01: Exportar o relatório · aceita · 2 de 2 concluídas',
      'História STO-02: Agendar a exportação · em execução · 0 de 1 concluídas',
      'Sem história · 0 de 1 concluídas',
    ]);
    const cells = within(screen.getByRole('table', { name: 'Tarefas da spec' }));
    expect(cells.getByText('História', { selector: '[aria-label^="História STO-02"] *' })).toBeTruthy();
    expect(cells.getByText('onda 2')).toBeTruthy();
  });

  it('a história aceita começa recolhida', async () => {
    open(detail({ stories: STORIES }));
    await groupNames();
    expect(screen.queryByText('TASK-01')).toBeNull();
    expect(screen.getByText('TASK-03')).toBeTruthy();
    const accepted = screen.getByRole('button', { name: /^História STO-01/ });
    expect(accepted.getAttribute('aria-expanded')).toBe('false');
    fireEvent.click(accepted);
    expect(screen.getByText('TASK-01')).toBeTruthy();
  });

  it('a tarefa sem história continua na lista', async () => {
    open(detail({ stories: STORIES, tasks: [...TASKS, task('TASK-10', 'pending', { story: 'STO-77' })] }));
    expect((await groupNames()).at(-1)).toBe('Sem história · 0 de 2 concluídas');
    for (const id of ['TASK-09', 'TASK-10']) expect(screen.getByText(id)).toBeTruthy();
  });

  it('stories_error mostra um aviso na spec', async () => {
    open(detail({ stories_error: 'arquivo de história ausente: STO-02.yml' }));
    expect(await screen.findByText('Histórias não puderam ser lidas')).toBeTruthy();
    expect(screen.getByText('arquivo de história ausente: STO-02.yml')).toBeTruthy();
    expect(screen.getByText('TASK-03')).toBeTruthy();
  });

  it('spec sem histórias fica como hoje', async () => {
    open(detail({ tasks: [task('TASK-01', 'approved'), task('TASK-02', 'approved', { wave: '2' })] }));
    expect(await groupNames()).toEqual(['Onda 1 · 0 de 1 concluídas', 'Onda 2 · 0 de 1 concluídas']);
    expect(screen.queryByRole('tab', { name: 'Plano' })).toBeNull();
    expect(screen.queryByText('Sem história')).toBeNull();
  });
});
