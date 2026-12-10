import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { within } from '@testing-library/react';
import type { OpenSpec, ProjectSummary, TaskSummary } from '../shared/api';
import { scopeBranch, scopeNodes } from './scope-nodes';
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

function task(id: string, status: string, type = 'tarefa'): TaskSummary {
  return { id, title: `Título ${id}`, status, type } as TaskSummary;
}

function spec(id: string, parent: string | undefined, tasks: TaskSummary[], status = 'planned'): OpenSpec {
  return { meta: { id, title: `Título ${id}`, parent, status } as OpenSpec['meta'], plan: false, plan_outdated: false, tasks };
}

const reviewTask = { ...task('TASK-01', 'awaiting_review'), pending_reviews: 1 };
const ACTIVE = [
  spec('SPEC-021', undefined, [], 'refined'),
  spec('SPEC-022', undefined, [reviewTask]),
  spec('SPEC-023', undefined, [task('TASK-01', 'blocked')]),
  spec('SPEC-030', undefined, [], 'draft'),
  spec('SPEC-031', undefined, [task('TASK-01', 'done')], 'implemented'),
];
const MANY = [...ACTIVE, ...[24, 25, 26, 27, 28, 29].map((n) => spec(`SPEC-0${String(n)}`, undefined, [task('TASK-01', 'in_progress')]))];
const activeLinks = () => within(screen.getByRole('navigation', { name: 'Em andamento' })).getAllByRole('link');

const PROJECTS = [project('PRJ-001'), project('PRJ-002', { archived: true })];
const SPECS = [
  spec('SPEC-003', 'PRJ-001', [task('TASK-01', 'done'), task('TASK-02', 'pending')]),
  spec('SPEC-006', undefined, [task('TASK-01', 'blocked'), task('TASK-02', 'done', 'historia')]),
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

  it('cada nó leva nível, título e progresso', () => {
    const [prj, ...rest] = scopeNodes(PROJECTS, SPECS);
    const specNode = prj.children?.[0];
    const [done, pending] = specNode?.children ?? [];
    expect([prj.level, prj.itemId, prj.title, prj.done, prj.total]).toEqual(['project', 'PRJ-001', 'PRJ-001', 1, 2]);
    expect([specNode?.level, specNode?.title, specNode?.done, specNode?.total]).toEqual(['spec', 'Título SPEC-003', 1, 2]);
    expect([done.level, done.done, done.total, done.blocked]).toEqual(['task', 1, 1, false]);
    expect([pending.done, pending.total, pending.blocked]).toEqual([0, 1, false]);
    const loose = rest.find((node) => node.id === 'SPEC-006')?.children ?? [];
    expect(loose[0].blocked).toBe(true);
    expect(loose[1].level).toBe('story');
  });
});

describe('scopeBranch', () => {
  const nodes = scopeNodes(PROJECTS, SPECS);

  it('sem seleção devolve as raízes sem filhos', () => {
    const branch = scopeBranch(nodes, undefined);
    expect(branch.nodes.map((node) => node.id)).toEqual(['PRJ-001', 'SPEC-006', 'SPEC-004', 'SPEC-005']);
    expect(branch.nodes.every((node) => node.children === undefined)).toBe(true);
    expect(branch.hidden).toBe(0);
    expect(branch.expanded).toEqual([]);
  });

  it('de uma tarefa devolve projeto, spec e a tarefa, só pelo ramo', () => {
    const branch = scopeBranch(nodes, 'SPEC-003/TASK-02');
    expect(branch.nodes.map((node) => node.id)).toEqual(['PRJ-001']);
    expect(branch.nodes[0].children?.map((node) => node.id)).toEqual(['SPEC-003']);
    expect(branch.nodes[0].children?.[0].children?.map((node) => node.id)).toEqual(['SPEC-003/TASK-02']);
    expect(branch.expanded).toEqual(['PRJ-001', 'SPEC-003']);
    expect(branch.hidden).toBe(1);
    expect(branch.parent?.id).toBe('SPEC-003');
  });

  it('de uma spec traz as tarefas dela como filhos', () => {
    const branch = scopeBranch(nodes, 'SPEC-003');
    const specNode = branch.nodes[0].children?.[0];
    expect(specNode?.children?.map((node) => node.id)).toEqual(['SPEC-003/TASK-01', 'SPEC-003/TASK-02']);
    expect(branch.hidden).toBe(0);
  });
});

describe('ScopeTree', () => {
  it('sem seleção mostra Em andamento com as specs por urgência, sem rascunho nem concluída', () => {
    render(<ScopeTree projects={PROJECTS} specs={ACTIVE} repo="Loja" />);
    expect(screen.getByText('Em andamento')).toBeTruthy();
    const links = activeLinks();
    expect(links.map((link) => link.getAttribute('href'))).toEqual(['/specs/SPEC-023', '/specs/SPEC-022', '/specs/SPEC-021']);
    expect(links.map((link) => link.textContent)).toEqual([
      expect.stringMatching(/SPEC-023.*1 bloqueada.*Título SPEC-023/),
      expect.stringMatching(/SPEC-022.*1 a conferir.*Título SPEC-022/),
      expect.stringMatching(/SPEC-021.*1 aprovação.*Título SPEC-021/),
    ]);
    expect(screen.queryByText('Raízes de Loja')).toBeNull();
    expect(screen.queryByRole('tree')).toBeNull();
    expect(screen.queryByText(/SPEC-030|SPEC-031|PRJ-001/)).toBeNull();
    expect(screen.queryByRole('link', { name: /Ver todas/ })).toBeNull();
  });

  it('com 9 specs ativas mostra 5 linhas e Ver todas (9), que leva ao Trabalho', () => {
    render(<ScopeTree projects={PROJECTS} specs={MANY} repo="Loja" />);
    const links = activeLinks();
    const more = screen.getByRole('link', { name: 'Ver todas (9)' });
    const rows = links.filter((link) => link !== more);
    expect(rows).toHaveLength(5);
    expect(rows.slice(0, 3).map((link) => link.getAttribute('href'))).toEqual(['/specs/SPEC-023', '/specs/SPEC-022', '/specs/SPEC-021']);
    expect(rows[3].textContent).toMatch(/1 em execução/);
    expect(more.getAttribute('href')).toBe('/projetos');
    expect(screen.queryByText(/SPEC-030|SPEC-031/)).toBeNull();
  });

  it('com 5 specs ativas mostra as 5, sem Ver todas', () => {
    render(<ScopeTree projects={PROJECTS} specs={MANY.slice(0, 7)} repo="Loja" />);
    expect(activeLinks()).toHaveLength(5);
    expect(screen.queryByRole('link', { name: /Ver todas/ })).toBeNull();
  });

  it('sem spec em andamento mostra o texto vazio', () => {
    render(<ScopeTree projects={PROJECTS} specs={[spec('SPEC-030', undefined, [], 'draft')]} repo="Loja" />);
    expect(screen.getByText('Nenhuma spec em andamento.')).toBeTruthy();
    expect(screen.queryByRole('link')).toBeNull();
  });

  it('com seleção mostra Ramo do escopo e a linha 1 irmão escondido · ver em SPEC-003', () => {
    render(<ScopeTree projects={PROJECTS} specs={SPECS} selected="SPEC-003/TASK-02" repo="Loja" />);
    expect(screen.getByText('Ramo do escopo')).toBeTruthy();
    expect(screen.getByText(/1 irmão escondido/)).toBeTruthy();
    expect(screen.getByRole('link', { name: 'ver em SPEC-003' }).getAttribute('href')).toBe('/specs/SPEC-003');
    expect(screen.getByRole('treeitem', { name: /^Tarefa\s*TASK-02/ }).getAttribute('aria-selected')).toBe('true');
    expect(screen.queryByText('SPEC-004')).toBeNull();
  });

  it('a linha do nó mostra o nível, o ID e o título', () => {
    render(<ScopeTree projects={PROJECTS} specs={SPECS} selected="SPEC-003/TASK-02" repo="Loja" />);
    const link = screen.getByRole('link', { name: /Tarefa\s*TASK-02/ });
    expect(link.textContent).toContain('Título TASK-02');
  });

  it('Enter navega ao endereço do nó', async () => {
    const user = userEvent.setup();
    render(<ScopeTree projects={PROJECTS} specs={SPECS} selected="SPEC-003" repo="Loja" />);
    screen.getByRole('treeitem', { name: /PRJ-001/ }).focus();
    await user.keyboard('{Enter}');
    expect(location.pathname).toBe('/projetos/PRJ-001');
  });

  it('clicar no link de um nó cria uma entrada só no histórico', async () => {
    const user = userEvent.setup();
    render(<ScopeTree projects={PROJECTS} specs={SPECS} repo="Loja" />);
    const link = screen.getByRole('link', { name: /SPEC-006/ });
    const before = history.length;
    await user.click(link);
    expect(history.length).toBe(before + 1);
    expect(location.pathname).toBe(link.getAttribute('href'));
  });
});
