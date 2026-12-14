import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { overview, projects } from './work-fixture';
import { buildWork } from './work-rows';
import { WorkCards, WorkList, WorkTree } from './work-views';

afterEach(cleanup);

const build = (over: Partial<WorkParams> = {}) => buildWork(projects, overview, { ...DEFAULT_WORK_PARAMS, ...over });
const TASKS = ['TASK-01', 'TASK-02', 'TASK-03'];

describe('vistas do Trabalho', () => {
  it('a Árvore abre o projeto e fecha as tarefas no nível Specs', () => {
    render(<WorkTree work={build()} expandSpecs={false} />);
    expect(screen.getByText('PRJ-001')).toBeTruthy();
    expect(screen.getByText('SPEC-001')).toBeTruthy();
    expect(screen.queryByText('TASK-01')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Abrir os filhos de SPEC-001' }));
    for (const id of TASKS) expect(screen.getByText(id)).toBeTruthy();
  });

  it('a Árvore abre as specs no nível Tarefas', () => {
    render(<WorkTree work={build({ level: 'tarefas' })} expandSpecs />);
    expect(screen.getByText('TASK-01')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Fechar os filhos de SPEC-001' }));
    expect(screen.queryByText('TASK-01')).toBeNull();
  });

  it('a Lista tem uma linha por item do nível', () => {
    render(<WorkList work={build()} />);
    const body = () => within(screen.getAllByRole('rowgroup').at(-1) as HTMLElement);
    expect(body().getAllByRole('row')).toHaveLength(1);
    expect(body().getByText('SPEC-001')).toBeTruthy();
    cleanup();
    render(<WorkList work={build({ level: 'tarefas' })} />);
    for (const id of TASKS) expect(screen.getByText(id)).toBeTruthy();
    expect(screen.getAllByRole('link', { name: 'SPEC-001' })).toHaveLength(3);
  });

  it('o Quadro tem um cartão por item, com o link do item', () => {
    const work = build();
    render(<WorkCards work={work} />);
    expect(screen.getAllByRole('listitem')).toHaveLength(work.list.length);
    expect(screen.getByRole('link', { name: /SPEC-001/ }).getAttribute('href')).toBe('/specs/SPEC-001');
  });

  it('as três vistas mostram os mesmos itens', () => {
    const work = build({ level: 'tarefas' });
    for (const view of [<WorkTree key="a" work={work} expandSpecs />, <WorkList key="b" work={work} />, <WorkCards key="c" work={work} />]) {
      render(view);
      for (const id of TASKS) expect(screen.getAllByText(id).length).toBeGreaterThan(0);
      cleanup();
    }
  });
});
