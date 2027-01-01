import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import type { Overview, SubtaskCount } from '../../shared/api';
import type { StorySummary } from '../../shared/story-api';
import type { SubtaskBrief } from '../../shared/task-summary';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { meta, task } from './work-fixture';
import css from './work-frame.module.css?raw';
import { WorkBoard } from './work-board';
import { withQuick } from './work-quick';
import { quickTask } from './work-quick-fixture';
import { buildWork, type Work } from './work-rows';
import { WorkList, WorkTree } from './work-views';

const ITEMS: SubtaskBrief[] = [
  { id: 'SUB-01', title: 'Recusa o cupom vazio', status: 'done' },
  { id: 'SUB-02', title: 'Recusa o cupom vencido', status: 'done' },
  { id: 'SUB-03', title: 'Texto de ajuda do cupom', status: 'cancelled' },
  { id: 'SUB-04', title: 'Aplica o desconto no total', status: 'in_progress' },
  { id: 'SUB-05', title: 'Mostra o desconto no recibo', status: 'pending' },
];
const LABELS = ['concluída', 'concluída', 'cancelada', 'em execução', 'pendente'];
const COUNT: SubtaskCount = { done: 2, total: 5, items: ITEMS };
const PARAMS: WorkParams = { ...DEFAULT_WORK_PARAMS, level: 'tarefas' };
const OPEN = 'Abrir as subtarefas de TASK-01';
const CLOSE = 'Fechar as subtarefas de TASK-01';

const overviewWith = (over: object = {}): Overview => ({
  project: 'x',
  specs: [{ meta: meta('SPEC-001', { status: 'planned' }), plan: true, plan_outdated: false, tasks: [task('TASK-01', 'in_progress', { subtasks: COUNT, ...over }), task('TASK-02', 'approved')] }],
  archived: [],
});
const archivedOverview: Overview = {
  project: 'x',
  specs: [],
  archived: [{ meta: meta('SPEC-001', { status: 'implemented' }), tasks: [task('TASK-01', 'done', { subtasks: COUNT })], tasks_total: 1, tasks_done: 1 }],
};

const workOf = (source = overviewWith(), params = PARAMS): Work => buildWork([], source, params);
const showTree = (work = workOf()) => render(<WorkTree work={work} expandSpecs expandStories />);
const rowOf = (id: string) => screen.getByText(id).closest('tr') as HTMLElement;
const titles = () => ITEMS.filter((item) => screen.queryByText(item.title) !== null).map((item) => item.title);
const allTitles = ITEMS.map((item) => item.title);
const open = () => fireEvent.click(screen.getByRole('button', { name: OPEN }));

afterEach(() => {
  cleanup();
  history.replaceState(null, '', '/');
});

describe('subtarefas na Árvore', () => {
  it('as subtarefas começam recolhidas e aparecem ao abrir a tarefa', () => {
    showTree();
    expect(titles()).toEqual([]);
    expect(rowOf('TASK-01').getAttribute('aria-expanded')).toBe('false');
    open();
    expect(titles()).toEqual(allTitles);
    ITEMS.forEach((item, index) => expect(within(rowOf(item.id)).getByText(LABELS[index])).toBeTruthy());
    fireEvent.click(screen.getByRole('button', { name: CLOSE }));
    expect(titles()).toEqual([]);
  });

  it('a linha da tarefa com subtarefas abre e fecha por clique, Enter e espaço', () => {
    showTree();
    const actions = [() => fireEvent.click(rowOf('TASK-01')), () => fireEvent.keyDown(rowOf('TASK-01'), { key: 'Enter' }), () => fireEvent.keyDown(rowOf('TASK-01'), { key: ' ' })];
    for (const act of actions) {
      act();
      expect(titles()).toEqual(allTitles);
      act();
      expect(titles()).toEqual([]);
    }
    expect(location.pathname).toBe('/');
  });

  describe.each([
    ['com subtarefas', COUNT, true],
    ['resumo sem a lista', { done: 0, total: 2 }, false],
    ['lista vazia', { done: 0, total: 0, items: [] }, false],
  ])('%s', (_name, subtasks, opens) => {
    it('só a tarefa com subtarefas ganha o botão de abrir', () => {
      showTree(workOf(overviewWith({ subtasks })));
      expect(screen.queryByRole('button', { name: OPEN }) !== null).toBe(opens);
      expect(rowOf('TASK-01').hasAttribute('aria-expanded')).toBe(opens);
      expect(screen.queryByRole('button', { name: /TASK-02/ })).toBeNull();
      expect(rowOf('TASK-02').hasAttribute('aria-expanded')).toBe(false);
      fireEvent.click(rowOf('TASK-02'));
      expect(location.pathname).toBe('/tarefas/SPEC-001/TASK-02');
    });
  });

  it('a subtarefa leva à página dela e não escreve progresso', () => {
    showTree();
    open();
    const row = rowOf('SUB-01');
    expect(within(row).getByText('Subtarefa')).toBeTruthy();
    expect(within(row).getByRole('link', { name: 'Abrir SUB-01' }).getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-01/SUB-01');
    const progress = row.querySelector('td[data-label="Progresso"]') as HTMLElement;
    expect(progress.childNodes).toHaveLength(0);
    fireEvent.keyDown(row, { key: 'Enter' });
    expect(location.pathname).toBe('/tarefas/SPEC-001/TASK-01/SUB-01');
  });

  it('a tarefa avulsa também abre as subtarefas', () => {
    const quick = quickTask('QT-001', 'in_progress', { progress: task('QT-001', 'in_progress', { wave: '', subtasks: COUNT }) });
    const empty: Overview = { project: 'x', specs: [], archived: [] };
    showTree(withQuick(workOf(empty), [quick], PARAMS));
    fireEvent.click(screen.getByRole('button', { name: 'Abrir as subtarefas de QT-001' }));
    expect(titles()).toEqual(allTitles);
    expect(screen.getByRole('link', { name: 'Abrir SUB-01' }).getAttribute('href')).toBe('/tarefas/QT-001/SUB-01');
  });

  it('a subtarefa de tarefa arquivada leva o selo Arquivada', () => {
    showTree(workOf(archivedOverview, { ...PARAMS, state: 'arquivadas' }));
    open();
    for (const item of ITEMS) expect(within(rowOf(item.id)).getByText('Arquivada')).toBeTruthy();
  });

  it('as subtarefas existem só na Árvore e não entram na contagem', () => {
    const work = workOf();
    expect(work.tasks).toBe(2);
    expect(work.list).toHaveLength(2);
    showTree(work);
    open();
    expect(titles()).toEqual(allTitles);
    cleanup();
    render(<WorkList work={work} />);
    expect(titles()).toEqual([]);
    cleanup();
    render(<WorkBoard work={work} params={PARAMS} />);
    expect(titles()).toEqual([]);
    expect(screen.getByText('2 de 5')).toBeTruthy();
  });

  describe.each([
    ['com o filtro de pendência', { pending: true }],
    ['com a busca', { search: 'TASK-01' }],
  ])('%s', (_name, filter) => {
    it('o filtro de pendência e a busca mantêm as subtarefas da tarefa que passa', () => {
      showTree(workOf({ ...overviewWith(), specs: [{ ...overviewWith().specs[0], tasks: [task('TASK-01', 'blocked', { subtasks: COUNT }), task('TASK-02', 'approved')] }] }, { ...PARAMS, ...filter }));
      expect(screen.queryByText('TASK-02')).toBeNull();
      open();
      expect(titles()).toEqual(allTitles);
    });
  });

  it('o espaço de quem não abre tem a largura do botão', () => {
    expect(css).toMatch(/\.leafSpace\s*\{[^}]*width: max\(calc\(var\(--space\) \* 10\), var\(--tap-min\)\);/);
  });

  it('a Árvore diz o nível de cada linha ao leitor de tela', () => {
    const story: StorySummary = { id: 'STO-01', title: 'Cupom no total', state: 'in_progress', order: 1, done: 0, total: 1, depends_on: [], current: true };
    const source = overviewWith({ story: 'STO-01' });
    showTree(workOf({ ...source, specs: [{ ...source.specs[0], stories: [story] }] }));
    open();
    const levels = ['Specs sem projeto', 'SPEC-001', 'STO-01', 'TASK-01', 'SUB-01'].map((text) => rowOf(text).getAttribute('aria-level'));
    expect(levels).toEqual(['1', '2', '3', '4', '5']);
  });

  it('a Árvore com subtarefas abertas não tem violações no axe', async () => {
    const { container } = render(
      <main>
        <WorkTree work={workOf()} expandSpecs expandStories />
      </main>,
    );
    open();
    const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(titles()).toEqual(allTitles);
    expect(result.violations).toEqual([]);
  });
});
