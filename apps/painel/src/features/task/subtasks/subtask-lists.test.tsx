import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import type { Overview, SubtaskCount } from '../../../shared/api';
import { DEFAULT_WORK_PARAMS } from '../../../shared/work-address';
import { SpecTasks } from '../../spec/spec-tasks';
import { WorkBoard } from '../../work/work-board';
import { meta, task } from '../../work/work-fixture';
import { withQuick } from '../../work/work-quick';
import { quickTask } from '../../work/work-quick-fixture';
import { buildWork } from '../../work/work-rows';
import { WorkList, WorkTree } from '../../work/work-views';

const COUNT: SubtaskCount = { done: 3, total: 5 };
const TASKS = [task('TASK-01', 'in_progress', { subtasks: COUNT }), task('TASK-02', 'approved')];
const OVERVIEW: Overview = {
  project: 'x',
  specs: [{ meta: meta('SPEC-001', { status: 'planned' }), plan: true, plan_outdated: false, tasks: TASKS }],
  archived: [],
};
const PARAMS = { ...DEFAULT_WORK_PARAMS, level: 'tarefas' as const };
const EMPTY: Overview = { project: 'x', specs: [], archived: [] };
const ONLY_RING = '0 de 1 concluídas';

const work = () => buildWork([], OVERVIEW, PARAMS);
const rowOf = (id: string) => screen.getByText(id).closest('tr') as HTMLElement;
const progressOf = (id: string) => rowOf(id).querySelector('td[data-label="Progresso"]') as HTMLElement;
const cardOf = (id: string) => screen.getByRole('link', { name: new RegExp(id) });

function expectOnlyFirstHasCount() {
  const first = within(progressOf('TASK-01'));
  expect(first.getByText('3 de 5')).toBeTruthy();
  expect(first.getByTitle('3 de 5 subtarefas feitas')).toBeTruthy();
  expect(progressOf('TASK-02').textContent).toBe(ONLY_RING);
}

afterEach(() => {
  cleanup();
  history.replaceState(null, '', '/');
});

describe('progresso das subtarefas nas listas', () => {
  it('a aba Tarefas mostra 3 de 5 só na tarefa com subtarefas', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    const first = within(progressOf('TASK-01'));
    expect(first.getByText('onda 1')).toBeTruthy();
    expect(first.getByText('3 de 5')).toBeTruthy();
    expect(progressOf('TASK-02').textContent).toBe('onda 1');
  });

  it('a Árvore mostra 3 de 5 só na tarefa com subtarefas', () => {
    render(<WorkTree work={work()} expandSpecs />);
    expectOnlyFirstHasCount();
  });

  it('a Lista mostra 3 de 5 só na tarefa com subtarefas', () => {
    render(<WorkList work={work()} />);
    expectOnlyFirstHasCount();
  });

  it('o Quadro mostra 3 de 5 só na tarefa com subtarefas', () => {
    render(<WorkBoard work={work()} params={PARAMS} />);
    expect(within(cardOf('TASK-01')).getByText('3 de 5')).toBeTruthy();
    expect(cardOf('TASK-02').textContent).toBe('SPEC-001 · TASK-02onda 1Tarefa TASK-02');
  });

  it('a avulsa com subtarefas mostra o progresso na Lista', () => {
    const quick = [
      quickTask('QT-001', 'in_progress', { progress: task('QT-001', 'in_progress', { wave: '', subtasks: COUNT }) }),
      quickTask('QT-002', 'approved'),
    ];
    const rows = withQuick(buildWork([], EMPTY, PARAMS), quick, PARAMS).quick ?? [];
    render(<WorkList work={{ ...work(), list: rows }} />);
    expect(within(progressOf('QT-001')).getByText('3 de 5')).toBeTruthy();
    expect(progressOf('QT-002').textContent).toBe(ONLY_RING);
  });

  it('Enter na linha com subtarefas abre a tarefa', () => {
    render(<WorkList work={work()} />);
    expect(within(progressOf('TASK-01')).getByText('3 de 5')).toBeTruthy();
    fireEvent.keyDown(rowOf('TASK-01'), { key: 'Enter' });
    expect(location.pathname).toBe('/tarefas/SPEC-001/TASK-01');
  });
});
