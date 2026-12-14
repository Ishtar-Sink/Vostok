import type { Overview, ProjectSummary } from '../../shared/api';

export const meta = (id: string, over: object = {}) => ({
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
export const task = (id: string, status: string, over: object = {}) => ({ id, title: `Tarefa ${id}`, status, wave: '1', profile: '', persona: '', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', ...over });
export const project = (id: string, over: Partial<ProjectSummary> = {}): ProjectSummary => ({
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

export const projects = [project('PRJ-001'), project('PRJ-002', { archived: true, status: 'archived' })];
export const overview: Overview = {
  project: 'x',
  specs: [
    { meta: meta('SPEC-001', { parent: 'PRJ-001' }), plan: true, plan_outdated: false, tasks: [task('TASK-01', 'done', { persona: 'dev' }), task('TASK-02', 'approved', { wave: '', persona: 'qa' }), task('TASK-03', 'blocked', { persona: 'arq' })] },
    { meta: meta('SPEC-004', { status: 'draft' }), plan: false, plan_outdated: false, tasks: [] },
  ],
  archived: [
    { meta: meta('SPEC-009', { status: 'implemented', parent: 'PRJ-001' }), tasks_total: 3, tasks_done: 3 },
    { meta: meta('SPEC-010', { status: 'cancelled' }), tasks_total: 2, tasks_done: 0 },
  ],
};

