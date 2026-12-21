import type { Overview, ProjectSummary } from '../../shared/api';
import { meta, project } from './work-fixture';

const open = (id: string, status: string, parent?: string) => ({ meta: meta(id, { status, ...(parent ? { parent } : {}) }), plan: false, plan_outdated: false, tasks: [] });
const closed = (id: string, status: string, parent?: string) => ({ meta: meta(id, { status, ...(parent ? { parent } : {}) }), tasks_total: 0, tasks_done: 0 });

const noTasks = { tasks_done: 0, tasks_total: 0 };

export const projects: ProjectSummary[] = [
  project('PRJ-001', { title: 'Loja virtual', specs_total: 16, by_status: [{ status: 'draft', count: 8 }, { status: 'implemented', count: 1 }, { status: 'archived', count: 7 }], ...noTasks }),
  project('PRJ-002', { title: 'Blog', specs_total: 16, by_status: [{ status: 'archived', count: 16 }], ...noTasks }),
  project('PRJ-003', { title: 'Newsletter', specs_total: 0, by_status: [], ...noTasks }),
  project('PRJ-004', { title: 'Painel interno', specs_total: 2, by_status: [{ status: 'draft', count: 1 }, { status: 'planned', count: 1 }], paused_at: '2026-12-21T19:30:00Z', paused_reason: 'prioridade mudou', ...noTasks }),
  project('PRJ-005', { title: 'Site antigo', status: 'closed', specs_total: 1, by_status: [{ status: 'archived', count: 1 }], ...noTasks }),
];

export const overview: Overview = {
  project: 'x',
  specs: [
    open('SPEC-001', 'draft', 'PRJ-001'),
    open('SPEC-002', 'planned', 'PRJ-001'),
    open('SPEC-003', 'draft', 'PRJ-004'),
    open('SPEC-004', 'planned', 'PRJ-004'),
    open('SPEC-005', 'draft'),
    open('SPEC-006', 'approved'),
  ],
  archived: [closed('SPEC-007', 'archived', 'PRJ-001'), closed('SPEC-008', 'archived', 'PRJ-002'), closed('SPEC-009', 'cancelled', 'PRJ-001'), closed('SPEC-010', 'archived', 'PRJ-005')],
};
