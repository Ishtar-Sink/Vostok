import { describe, expect, it } from 'vitest';
import type { Overview, ProjectSummary } from '../../shared/api';
import { buildWork } from './work-rows';

const meta = (id: string, over: object = {}) => ({
  id,
  title: `Título ${id}`,
  status: 'approved',
  type: 'feature',
  author: 'a',
  created_at: '2026-12-01T10:00:00Z',
  updated_at: '2026-12-05T10:00:00Z',
  refined_at: '',
  approved_at: '',
  adjustments: '0',
  ...over,
});
const task = (id: string, status: string, over: object = {}) => ({ id, title: `Tarefa ${id}`, status, wave: '1', profile: '', persona: '', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', ...over });
const project = (id: string, over: Partial<ProjectSummary> = {}): ProjectSummary => ({
  id,
  title: `Projeto ${id}`,
  status: 'approved',
  created_at: '2026-12-01T10:00:00Z',
  archived: false,
  specs_total: 2,
  by_status: [{ status: 'draft', count: 1 }],
  tasks_done: 1,
  tasks_total: 2,
  ...over,
});

const projects = [project('PRJ-001'), project('PRJ-002', { archived: true, status: 'archived' })];
const overview: Overview = {
  project: 'x',
  specs: [
    { meta: meta('SPEC-001', { parent: 'PRJ-001' }), plan: true, plan_outdated: false, tasks: [task('TASK-01', 'done'), task('TASK-02', 'approved', { wave: '' })] },
    { meta: meta('SPEC-004', { status: 'draft' }), plan: false, plan_outdated: false, tasks: [] },
  ],
  archived: [
    { meta: meta('SPEC-009', { status: 'implemented', parent: 'PRJ-001' }), tasks_total: 3, tasks_done: 3 },
    { meta: meta('SPEC-010', { status: 'cancelled' }), tasks_total: 2, tasks_done: 0 },
  ],
};

const ids = (rows: { id: string }[]) => rows.map((row) => row.id);

describe('buildWork', () => {
  it('a árvore começa nos projetos e nas specs sem projeto', () => {
    expect(ids(buildWork(projects, overview, 'ativas').roots)).toEqual(['PRJ-001', 'SPEC-004']);
  });

  it('os filhos do projeto são as specs dele, e os da spec, as tarefas', () => {
    expect(ids(buildWork(projects, overview, 'ativas').childrenOf('PRJ-001'))).toEqual(['SPEC-001']);
    expect(ids(buildWork(projects, overview, 'arquivadas').childrenOf('PRJ-001'))).toEqual(['SPEC-009']);
    expect(ids(buildWork(projects, overview, 'todas').childrenOf('PRJ-001'))).toEqual(['SPEC-001', 'SPEC-009']);
    expect(ids(buildWork(projects, overview, 'ativas').childrenOf('SPEC-001'))).toEqual(['TASK-01', 'TASK-02']);
  });

  it('o progresso é de tarefas concluídas', () => {
    const work = buildWork(projects, overview, 'ativas');
    const spec = work.childrenOf('PRJ-001')[0];
    expect([spec.done, spec.total]).toEqual([1, 2]);
    const tasks = work.childrenOf('SPEC-001');
    expect([tasks[0].done, tasks[0].total]).toEqual([1, 1]);
    expect([tasks[1].done, tasks[1].total]).toEqual([0, 1]);
    expect(work.roots[0].hasChildren).toBe(true);
    expect(work.roots[1].hasChildren).toBe(false);
  });

  it('a lista traz nível, ID, título, pai e status', () => {
    const rows = buildWork(projects, overview, 'ativas').list;
    expect(rows.map((row) => `${row.level}:${row.id}`)).toEqual(['project:PRJ-001', 'spec:SPEC-001', 'spec:SPEC-004', 'task:TASK-01', 'task:TASK-02']);
    expect(rows.find((row) => row.id === 'TASK-01')?.parent).toBe('SPEC-001');
    expect(rows.find((row) => row.id === 'SPEC-004')?.parent).toBeNull();
    expect(rows.find((row) => row.id === 'SPEC-001')?.parent).toBe('PRJ-001');
    expect(rows.find((row) => row.id === 'SPEC-004')?.title).toBe('Título SPEC-004');
    expect(rows.find((row) => row.id === 'TASK-01')?.href).toBe('/tarefas/SPEC-001/TASK-01');
  });

  it('a cancelada tem o seu estado', () => {
    expect(ids(buildWork(projects, overview, 'canceladas').list)).toEqual(['SPEC-010']);
    expect(ids(buildWork(projects, overview, 'todas').list)).toContain('SPEC-010');
    expect(ids(buildWork(projects, overview, 'ativas').list)).not.toContain('SPEC-010');
    expect(ids(buildWork(projects, overview, 'arquivadas').list)).not.toContain('SPEC-010');
    expect(ids(buildWork(projects, overview, 'arquivadas').list)).toContain('SPEC-009');
  });

  it('o detalhe do projeto e o da spec dizem o que cada um tem', () => {
    const work = buildWork(projects, overview, 'ativas');
    expect(work.roots[0].detail).toEqual(['2 specs', '1 rascunho']);
    expect(work.childrenOf('PRJ-001')[0].detail[0]).toBe('Recurso');
    expect(work.childrenOf('SPEC-001')[0].detail).toEqual(['onda 1']);
    expect(work.childrenOf('SPEC-001')[1].detail).toEqual([]);
  });

  it('aceita a resposta de um recurso só', () => {
    expect(buildWork(projects, { project: 'x' } as Overview, 'ativas').roots.map((row) => row.id)).toEqual(['PRJ-001']);
    expect(buildWork(undefined, overview, 'ativas').roots.map((row) => row.id)).toEqual(['SPEC-001', 'SPEC-004']);
    expect(buildWork(undefined, {} as Overview, 'todas').list).toEqual([]);
  });
});
