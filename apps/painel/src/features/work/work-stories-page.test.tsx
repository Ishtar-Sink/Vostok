import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Overview } from '../../shared/api';
import type { StorySummary } from '../../shared/story-api';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { meta, overview as plainOverview, projects, task } from './work-fixture';
import { WorkPage } from './work-page';

const story = (id: string, title: string, over: Partial<StorySummary> = {}): StorySummary => ({ id, title, state: 'planned', order: 1, done: 0, total: 1, depends_on: [], current: false, ...over });
const overview: Overview = {
  project: 'x',
  specs: [
    {
      meta: meta('SPEC-020', { status: 'planned' }),
      plan: false,
      plan_outdated: false,
      tasks: [task('TASK-01', 'done', { story: 'STO-01' }), task('TASK-02', 'in_progress', { story: 'STO-02' }), task('TASK-03', 'approved', { type: 'historia' })],
      stories: [story('STO-01', 'Exportar', { state: 'ready', done: 1 }), story('STO-02', 'Agendar', { state: 'in_progress' }), story('STO-03', 'Enviar', { state: 'held' })],
    },
  ],
  archived: [],
};
const broken: Overview = { ...overview, specs: [{ ...overview.specs[0], stories: undefined, stories_error: 'arquivo de história ausente: STO-02.yml' }] };

const show = (over: Partial<WorkParams> = {}, source = overview) => {
  vi.stubGlobal('fetch', vi.fn((url: string) => Promise.resolve(new Response(JSON.stringify(url.includes('/api/visao') ? source : { projects }), { status: 200 }))));
  return render(<WorkPage params={{ ...DEFAULT_WORK_PARAMS, ...over }} version={0} />);
};
const rowOf = async (id: string) => (await screen.findByText(id)).closest('tr') as HTMLElement;

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  history.replaceState(null, '', '/');
});

describe('Trabalho com histórias', () => {
  it('a Árvore abre a história com Enter e mostra as tarefas', async () => {
    show({ level: 'historias' });
    const row = await rowOf('STO-01');
    expect(row.getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByText('TASK-01')).toBeNull();
    fireEvent.keyDown(row, { key: 'Enter' });
    expect((await rowOf('STO-01')).getAttribute('aria-expanded')).toBe('true');
    expect(screen.getByText('TASK-01')).toBeTruthy();
  });

  it('no nível Tarefas a Árvore já abre as histórias', async () => {
    show({ level: 'tarefas' });
    expect((await rowOf('STO-02')).getAttribute('aria-expanded')).toBe('true');
    for (const id of ['TASK-01', 'TASK-02', 'TASK-03']) expect(screen.getByText(id)).toBeTruthy();
  });

  it('a Lista do nível Tarefas diz a história de cada tarefa', async () => {
    show({ view: 'lista', level: 'tarefas' });
    expect(within(await rowOf('TASK-01')).getByText('STO-01')).toBeTruthy();
    expect(within(await rowOf('TASK-02')).getByText('STO-02')).toBeTruthy();
    expect(within(await rowOf('TASK-03')).queryByText(/^STO-/)).toBeNull();
  });

  it('o Quadro por história tem uma coluna por estado', async () => {
    show({ view: 'quadro', level: 'historias' });
    const ready = await screen.findByRole('list', { name: 'Prontas para o aceite' });
    expect(within(ready).getByText('SPEC-020 · STO-01')).toBeTruthy();
    expect(within(ready).getByText('História')).toBeTruthy();
    expect(within(ready).getByText('1/1')).toBeTruthy();
    expect(screen.getAllByRole('heading', { level: 2 }).map((title) => title.textContent)).toEqual(['Prontas para o aceite1', 'Em execução1', 'À espera de aceite1']);
    expect(screen.getByText('Colunas vazias: Em correção, A fazer, Aceitas, Canceladas.')).toBeTruthy();
  });

  it('o cartão da tarefa diz a spec, a história e a tarefa', async () => {
    show({ view: 'quadro', level: 'tarefas' });
    expect(await screen.findByText('SPEC-020 · STO-01 · TASK-01')).toBeTruthy();
    expect(screen.getByText('SPEC-020 · TASK-03')).toBeTruthy();
  });

  it('só a história tem a marca História, e a tarefa do tipo historia mostra Tarefa', async () => {
    show({ level: 'tarefas' });
    for (const id of ['STO-01', 'STO-02', 'STO-03']) expect(within(await rowOf(id)).getByText('História')).toBeTruthy();
    expect(within(await rowOf('TASK-03')).getByText('Tarefa')).toBeTruthy();
    expect(screen.getAllByText('História')).toHaveLength(3);
  });

  it('o nível Histórias só aparece quando há histórias', async () => {
    const levels = async () => within(await screen.findByRole('group', { name: 'Nível' })).getAllByRole('radio').map((option) => option.getAttribute('value'));
    show();
    expect(await levels()).toEqual(['specs', 'historias', 'tarefas']);
    fireEvent.click(screen.getByRole('radio', { name: 'Histórias' }));
    expect(location.search).toBe('?nivel=historias');
    cleanup();
    show({}, plainOverview);
    expect(await levels()).toEqual(['specs', 'tarefas']);
    cleanup();
    show({ level: 'historias' }, plainOverview);
    expect(await levels()).toEqual(['specs', 'historias', 'tarefas']);
  });

  it('stories_error mostra um aviso no Trabalho', async () => {
    show({}, broken);
    expect(await screen.findByText('Histórias da SPEC-020 não puderam ser lidas')).toBeTruthy();
    expect(screen.getByText('arquivo de história ausente: STO-02.yml')).toBeTruthy();
  });

  it('o Abrir da história leva ao mapa da spec', async () => {
    show({ view: 'lista', level: 'historias' });
    const row = within(await rowOf('STO-01'));
    expect(row.getByRole('link', { name: 'Abrir STO-01' }).getAttribute('href')).toBe('/specs/SPEC-020?aba=plano');
    expect(row.getByRole('link', { name: 'SPEC-020' }).getAttribute('href')).toBe('/specs/SPEC-020');
  });

  it('o Trabalho com histórias não tem violações no axe', async () => {
    for (const view of ['arvore', 'lista', 'quadro'] as const) {
      const { container } = show({ view, level: 'historias' });
      await screen.findByText(view === 'quadro' ? 'SPEC-020 · STO-01' : 'STO-01');
      const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
      expect(result.violations.map((violation) => violation.id)).toEqual([]);
      cleanup();
    }
  });
});
