import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { OpenSpec, ProjectSummary, TaskSummary } from '../shared/api';
import { ancestorIds, scopeNodes } from './scope-nodes';
import { ScopeTree } from './scope-tree';

afterEach(cleanup);
beforeEach(() => {
  history.replaceState(null, '', '/');
});

function project(id: string, overrides: Partial<ProjectSummary> = {}): ProjectSummary {
  return {
    id,
    title: id,
    status: 'active',
    created_at: '',
    archived: false,
    specs_total: 1,
    by_status: [],
    tasks_done: 1,
    tasks_total: 2,
    ...overrides,
  };
}

function task(id: string, status: string): TaskSummary {
  return { id, title: id, status } as TaskSummary;
}

function spec(id: string, parent: string | undefined, tasks: TaskSummary[]): OpenSpec {
  return { meta: { id, title: id, parent } as OpenSpec['meta'], plan: false, plan_outdated: false, tasks };
}

const PROJECTS = [project('PRJ-001'), project('PRJ-002', { archived: true })];
const SPECS = [
  spec('SPEC-003', 'PRJ-001', [task('TASK-01', 'done'), task('TASK-02', 'pending')]),
  spec('SPEC-004', undefined, []),
  spec('SPEC-005', 'PRJ-009', []),
];

describe('scopeNodes', () => {
  it('projeto aberto vira nó raiz com as specs filhas', () => {
    const nodes = scopeNodes(PROJECTS, SPECS);
    expect(nodes.map((node) => node.id)).not.toContain('PRJ-002');
    expect(nodes[0].id).toBe('PRJ-001');
    expect(nodes[0].children?.map((node) => node.id)).toEqual(['SPEC-003']);
  });

  it('spec sem pai ou com pai desconhecido vira nó raiz', () => {
    expect(scopeNodes(PROJECTS, SPECS).map((node) => node.id)).toEqual(['PRJ-001', 'SPEC-004', 'SPEC-005']);
  });

  it('a spec leva as tarefas como filhos e o href de cada nível', () => {
    const [prj] = scopeNodes(PROJECTS, SPECS);
    const specNode = prj.children?.[0];
    const taskNode = specNode?.children?.[1];
    expect([prj.href, specNode?.href, taskNode?.href]).toEqual([
      '/projetos/PRJ-001',
      '/specs/SPEC-003',
      '/tarefas/SPEC-003/TASK-02',
    ]);
    expect([prj.id, specNode?.id, taskNode?.id]).toEqual(['PRJ-001', 'SPEC-003', 'SPEC-003/TASK-02']);
  });

  it('o meta mostra o progresso concluídas/total', () => {
    const [prj] = scopeNodes(PROJECTS, SPECS);
    expect(prj.meta).toBe('1/2');
    expect(prj.children?.[0].meta).toBe('1/2');
  });

  it('spec sem tarefas não leva children', () => {
    expect(scopeNodes(PROJECTS, SPECS)[1].children).toBeUndefined();
  });

  it('ancestorIds de uma tarefa devolve a spec e o projeto', () => {
    const nodes = scopeNodes(PROJECTS, SPECS);
    expect(ancestorIds('SPEC-003/TASK-02', nodes)).toEqual(['PRJ-001', 'SPEC-003']);
    expect(ancestorIds('NAO-EXISTE', nodes)).toEqual([]);
  });
});

describe('ScopeTree', () => {
  it('a árvore tem o papel tree e o nome Escopo', () => {
    render(<ScopeTree projects={PROJECTS} specs={SPECS} />);
    expect(screen.getByRole('tree', { name: 'Escopo' })).toBeTruthy();
  });

  it('abre com os pais da rota selecionados expandidos', () => {
    render(<ScopeTree projects={PROJECTS} specs={SPECS} selected="SPEC-003/TASK-02" />);
    expect(screen.getByRole('link', { name: 'TASK-02' })).toBeTruthy();
    const item = screen.getByRole('treeitem', { name: 'TASK-02' });
    expect(item.getAttribute('aria-selected')).toBe('true');
  });

  it('a seta para a direita abre um projeto fechado', async () => {
    const user = userEvent.setup();
    render(<ScopeTree projects={PROJECTS} specs={SPECS} />);
    expect(screen.queryByText('SPEC-003')).toBeNull();
    screen.getByRole('treeitem', { name: /PRJ-001/ }).focus();
    await user.keyboard('{ArrowRight}');
    expect(screen.getByText('SPEC-003')).toBeTruthy();
  });

  it('Enter navega ao endereço do nó', async () => {
    const user = userEvent.setup();
    render(<ScopeTree projects={PROJECTS} specs={SPECS} />);
    screen.getByRole('treeitem', { name: /PRJ-001/ }).focus();
    await user.keyboard('{Enter}');
    expect(location.pathname).toBe('/projetos/PRJ-001');
  });

  it('clicar no link de um nó cria uma entrada só no histórico', async () => {
    const user = userEvent.setup();
    render(<ScopeTree projects={PROJECTS} specs={SPECS} />);
    const link = screen.getByRole('link', { name: 'PRJ-001' });
    const before = history.length;
    await user.click(link);
    expect(history.length).toBe(before + 1);
    expect(location.pathname).toBe(link.getAttribute('href'));
  });
});
