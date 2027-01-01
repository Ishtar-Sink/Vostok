import { describe, expect, it } from 'vitest';
import type { ArchivedSpec, OpenSpec, Overview } from '../../shared/api';
import type { StorySummary } from '../../shared/story-api';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { meta, overview, projects, task } from './work-fixture';
import { buildWork, progressText, type Work, type WorkRow } from './work-rows';

const story = (id: string, title: string, over: Partial<StorySummary> = {}): StorySummary => ({ id, title, state: 'planned', order: 1, done: 0, total: 2, depends_on: [], current: false, ...over });
const STORIES = [
  story('STO-01', 'Exportar', { state: 'ready', done: 2 }),
  story('STO-02', 'Agendar', { state: 'in_progress', total: 1, depends_on: ['STO-01'], current: true }),
];
const TASKS = [
  task('TASK-01', 'done', { story: 'STO-01' }),
  task('TASK-02', 'done', { story: 'STO-01' }),
  task('TASK-03', 'blocked', { story: 'STO-02' }),
  task('TASK-04', 'approved'),
];
const open: OpenSpec = { meta: meta('SPEC-020', { status: 'planned' }), plan: false, plan_outdated: false, tasks: TASKS, stories: STORIES };
const closed: ArchivedSpec = { meta: meta('SPEC-030', { status: 'archived' }), tasks_total: 4, tasks_done: 4, tasks: TASKS, stories: STORIES };
const withStories = (over: Partial<Overview> = {}): Overview => ({ project: 'x', specs: [open], archived: [], ...over });

const build = (params: Partial<WorkParams> = {}, source = withStories()) => buildWork([], source, { ...DEFAULT_WORK_PARAMS, ...params });
const ids = (rows: WorkRow[]) => rows.map((row) => row.id);
/** Todas as linhas da Árvore, com a profundidade de cada uma. */
function tree(work: Work): [string, number][] {
  const walk = (row: WorkRow): WorkRow[] => [row, ...(row.hasChildren ? work.childrenOf(row.key).flatMap(walk) : [])];
  return work.roots.flatMap(walk).map((row) => [row.id, row.depth]);
}

describe('histórias no Trabalho', () => {
  it('a Árvore põe as histórias entre a spec e a tarefa', () => {
    const work = build();
    expect(tree(work).slice(1)).toEqual([['SPEC-020', 1], ['STO-01', 2], ['TASK-01', 3], ['TASK-02', 3], ['STO-02', 2], ['TASK-03', 3], ['TASK-04', 2]]);
    const [first, second] = work.childrenOf('SPEC-020');
    expect(first).toMatchObject({ key: 'SPEC-020/STO-01', level: 'story', status: 'ready', statusLabel: 'pronta para o aceite', tone: 'warning', parent: 'SPEC-020', href: '/historias/SPEC-020/STO-01', detail: [] });
    expect(progressText(first)).toBe('2 de 2 tarefas');
    expect(second.detail).toEqual(['depende de STO-01', 'história da vez']);
  });

  it('a tarefa sem história fica direto na spec', () => {
    const work = build();
    expect(ids(work.childrenOf('SPEC-020'))).toEqual(['STO-01', 'STO-02', 'TASK-04']);
    const unread = build({}, withStories({ specs: [{ ...open, stories: undefined, stories_error: 'ilegível' }] }));
    expect(ids(unread.childrenOf('SPEC-020'))).toEqual(['TASK-01', 'TASK-02', 'TASK-03', 'TASK-04']);
  });

  it('o nível Histórias lista uma linha por história', () => {
    const work = build({ level: 'historias' });
    expect(work.list.map((row) => [row.level, row.id, row.depth])).toEqual([['story', 'STO-01', 0], ['story', 'STO-02', 0]]);
  });

  it('a busca por história traz as tarefas dela', () => {
    for (const search of ['agendar', 'STO-02']) {
      const work = build({ search });
      expect(ids(work.childrenOf('SPEC-020'))).toEqual(['STO-02']);
      expect(ids(work.childrenOf('SPEC-020/STO-02'))).toEqual(['TASK-03']);
      expect(work.tasks).toBe(1);
    }
    const byTask = build({ search: 'TASK-01' });
    expect(tree(byTask).slice(1)).toEqual([['SPEC-020', 1], ['STO-01', 2], ['TASK-01', 3]]);
  });

  it('com pendência sobram a história pronta e a que tem tarefa pendente', () => {
    const waiting = story('STO-03', 'Enviar', { state: 'held' });
    const source = withStories({ specs: [{ ...open, stories: [...STORIES, waiting] }] });
    const work = build({ pending: true }, source);
    expect(tree(work).slice(1)).toEqual([['SPEC-020', 1], ['STO-01', 2], ['STO-02', 2], ['TASK-03', 3]]);
    expect(work.childrenOf('SPEC-020').map((row) => row.hasChildren)).toEqual([false, true]);
    expect(ids(build({ pending: true, level: 'historias' }, source).list)).toEqual(['STO-01', 'STO-02']);
    expect(ids(build({ pending: true, level: 'historias', search: 'agendar' }, source).list)).toEqual(['STO-02']);
    const onlyReady = withStories({ specs: [{ ...open, tasks: TASKS.slice(0, 2), stories: [STORIES[0]] }] });
    expect(tree(build({ pending: true }, onlyReady)).slice(1)).toEqual([['SPEC-020', 1], ['STO-01', 2]]);
  });

  it('a história pronta tem pendência de aprovação', () => {
    const [ready, running] = build().childrenOf('SPEC-020');
    expect([ready.pendency, ready.pendencyTone]).toEqual(['1 aprovação', 'primary']);
    expect([running.pendency, running.pendencyTone]).toEqual(['', undefined]);
  });

  it('a história pronta arquivada não tem pendência', () => {
    const source = withStories({ specs: [], archived: [closed] });
    expect(build({ state: 'arquivadas' }, source).childrenOf('SPEC-030')[0]).toMatchObject({ status: 'ready', pendency: '' });
    expect(ids(build({ state: 'arquivadas', pending: true, level: 'historias' }, source).list)).not.toContain('STO-01');
  });

  it('a spec sem histórias monta as mesmas linhas de hoje', () => {
    const work = buildWork(projects, overview, DEFAULT_WORK_PARAMS);
    expect(tree(work)).toEqual([['PRJ-001', 0], ['SPEC-001', 1], ['TASK-01', 2], ['TASK-02', 2], ['TASK-03', 2]]);
    const tasks = buildWork(projects, overview, { ...DEFAULT_WORK_PARAMS, level: 'tarefas' }).list;
    expect(tasks.map((row) => row.detail)).toEqual([['onda 1'], [], ['onda 1']]);
    expect(tasks.every((row) => row.story === undefined)).toBe(true);
  });

  it('a spec arquivada também mostra as histórias', () => {
    const work = build({ state: 'arquivadas' }, withStories({ specs: [], archived: [closed] }));
    expect(ids(work.childrenOf('SPEC-030'))).toEqual(['STO-01', 'STO-02', 'TASK-04']);
    expect(work.childrenOf('SPEC-030')[0].archived).toBe(true);
  });
});
