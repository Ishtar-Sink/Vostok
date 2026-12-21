import type { Overview, ProjectSummary } from '../../shared/api';
import { meta, project, task } from './work-fixture';

const waveOf = (wave: string) => (wave ? { project_wave: wave } : {});
const open = (id: string, status: string, parent: string, wave = '', tasks: ReturnType<typeof task>[] = []) => ({
  meta: meta(id, { status, parent, ...waveOf(wave) }),
  plan: false,
  plan_outdated: false,
  tasks,
});
const closed = (id: string, status: string, parent: string, wave = '') => ({
  meta: meta(id, { status, parent, ...waveOf(wave) }),
  tasks_total: 0,
  tasks_done: 0,
});

export const projects: ProjectSummary[] = [
  project('PRJ-001', { title: 'Loja virtual', specs_total: 13, by_status: [{ status: 'draft', count: 5 }, { status: 'planned', count: 1 }, { status: 'implemented', count: 1 }, { status: 'archived', count: 6 }], tasks_done: 0, tasks_total: 0 }),
  project('PRJ-002', { title: 'Blog', specs_total: 2, by_status: [{ status: 'draft', count: 1 }, { status: 'planned', count: 1 }], tasks_done: 0, tasks_total: 0 }),
  project('PRJ-003', { title: 'Newsletter', specs_total: 1, by_status: [{ status: 'draft', count: 1 }], tasks_done: 0, tasks_total: 0 }),
];

export const overview: Overview = {
  project: 'x',
  specs: [
    open('SPEC-003', 'implemented', 'PRJ-001', '1'),
    open('SPEC-007', 'draft', 'PRJ-001', '2'),
    open('SPEC-008', 'draft', 'PRJ-001', '2'),
    open('SPEC-009', 'draft', 'PRJ-001', '2'),
    open('SPEC-010', 'planned', 'PRJ-001', '3', [task('TASK-01', 'pending')]),
    open('SPEC-011', 'draft', 'PRJ-001', '3'),
    open('SPEC-012', 'draft', 'PRJ-001'),
    open('SPEC-015', 'draft', 'PRJ-002'),
    open('SPEC-016', 'planned', 'PRJ-002', '', [task('TASK-01', 'pending')]),
    open('SPEC-018', 'draft', 'PRJ-003', '2'),
  ],
  archived: [
    closed('SPEC-001', 'archived', 'PRJ-001', '1'),
    closed('SPEC-002', 'archived', 'PRJ-001', '1'),
    closed('SPEC-004', 'archived', 'PRJ-001', '2'),
    closed('SPEC-005', 'archived', 'PRJ-001', '2'),
    closed('SPEC-006', 'cancelled', 'PRJ-001', '2'),
    closed('SPEC-013', 'archived', 'PRJ-001'),
    closed('SPEC-014', 'archived', 'PRJ-001', '10'),
  ],
};
