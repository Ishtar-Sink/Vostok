import { describe, expect, it } from 'vitest';
import type { OpenSpec, TaskSummary } from '../shared/api';
import { ACTIVE_LIMIT, activeSpecs } from './active-specs';

const task = (id: string, status: string, over: Partial<TaskSummary> = {}): TaskSummary => ({ id, title: `Título ${id}`, status, type: 'tarefa', ...over }) as TaskSummary;

function spec(id: string, status: string, tasks: TaskSummary[] = [], over: Partial<OpenSpec['meta']> & { plan?: boolean } = {}): OpenSpec {
  const { plan = false, ...meta } = over;
  return { meta: { id, title: `Título ${id}`, status, updated_at: '2026-12-01T10:00:00Z', ...meta } as OpenSpec['meta'], plan, plan_outdated: false, tasks };
}

const ids = (specs: OpenSpec[]) => activeSpecs(specs).map((item) => item.id);

const BLOCKED = spec('SPEC-001', 'planned', [task('TASK-01', 'blocked')]);
const REVIEW = spec('SPEC-002', 'planned', [task('TASK-01', 'awaiting_review', { pending_reviews: 2 }), task('TASK-02', 'awaiting_review', { pending_reviews: 1 })]);
const APPROVE = spec('SPEC-003', 'refined');
const RUNNING = spec('SPEC-004', 'planned', [task('TASK-01', 'in_progress'), task('TASK-02', 'queued'), task('TASK-03', 'validating')]);
const IDLE = spec('SPEC-005', 'approved');

describe('activeSpecs', () => {
  it('o limite da lista é 5', () => {
    expect(ACTIVE_LIMIT).toBe(5);
  });

  it('ficam de fora o rascunho, a concluída, a cancelada e a arquivada', () => {
    const specs = [
      spec('SPEC-001', 'draft'),
      spec('SPEC-002', 'implemented', [task('TASK-01', 'done')]),
      spec('SPEC-003', 'cancelled'),
      spec('SPEC-004', 'planned', [], { cancelled_at: '2026-12-02T10:00:00Z' }),
      spec('SPEC-005', 'refined'),
      spec('SPEC-006', 'approved'),
      spec('SPEC-007', 'planned'),
    ];
    expect(ids(specs).sort()).toEqual(['SPEC-005', 'SPEC-006', 'SPEC-007']);
  });

  it('a ordem é bloqueada, a conferir, a aprovar, em execução e aguarda o agente', () => {
    const list = activeSpecs([IDLE, RUNNING, APPROVE, REVIEW, BLOCKED]);
    expect(list.map((item) => item.id)).toEqual(['SPEC-001', 'SPEC-002', 'SPEC-003', 'SPEC-004', 'SPEC-005']);
    expect(list.map((item) => item.urgency)).toEqual(['blocked', 'review', 'approval', 'running', 'agent']);
  });

  it('a spec com mais de uma pendência fica na mais urgente', () => {
    const both = spec('SPEC-009', 'planned', [task('TASK-01', 'awaiting_review', { pending_reviews: 1 }), task('TASK-02', 'blocked'), task('TASK-03', 'pending')]);
    expect(activeSpecs([both])[0]).toMatchObject({ urgency: 'blocked', pending: '1 bloqueada', href: '/specs/SPEC-009', title: 'Título SPEC-009' });
  });

  it('na mesma urgência, a mais recente vem antes', () => {
    const older = spec('SPEC-007', 'refined', [], { updated_at: '2026-12-01T10:00:00Z' });
    const newer = spec('SPEC-006', 'refined', [], { updated_at: '2026-12-03T10:00:00Z' });
    expect(ids([older, newer])).toEqual(['SPEC-006', 'SPEC-007']);
    expect(ids([spec('SPEC-006', 'refined'), spec('SPEC-007', 'refined')])).toEqual(['SPEC-007', 'SPEC-006']);
  });

  it('a pendência usa as palavras do painel', () => {
    const pending = (item: OpenSpec) => activeSpecs([item])[0].pending;
    expect(pending(BLOCKED)).toBe('1 bloqueada');
    expect(pending(REVIEW)).toBe('3 a conferir');
    expect(pending(APPROVE)).toBe('1 aprovação');
    expect(pending(spec('SPEC-008', 'approved', [task('TASK-01', 'pending'), task('TASK-02', 'executed')], { plan: true }))).toBe('3 aprovações');
    expect(pending(RUNNING)).toBe('3 em execução');
    expect(pending(IDLE)).toBe('aguarda o agente');
  });

  it('a pendência no plural segue as palavras do painel', () => {
    const twoBlocked = spec('SPEC-011', 'planned', [task('TASK-01', 'blocked'), task('TASK-02', 'blocked')]);
    expect(activeSpecs([twoBlocked])[0].pending).toBe('2 bloqueadas');
  });

  it('a tarefa aguardando conferência sem evidência a conferir não conta como a conferir', () => {
    const waiting = spec('SPEC-010', 'planned', [task('TASK-01', 'awaiting_review', { pending_reviews: 0 }), task('TASK-02', 'awaiting_review')]);
    expect(activeSpecs([waiting])[0]).toMatchObject({ urgency: 'agent', pending: 'aguarda o agente' });
  });
});
