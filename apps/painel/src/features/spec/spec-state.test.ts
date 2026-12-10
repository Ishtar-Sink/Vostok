import { describe, expect, it } from 'vitest';
import type { SpecDetail, TaskSummary } from '../../shared/api';
import { specState } from './spec-state';

const task = (id: string, status: string, over: Partial<TaskSummary> = {}): TaskSummary => ({
  id, title: id, status, wave: '1', profile: '', persona: '', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', ...over,
});
const aval = { desde: 'planned', ate: 'implemented', motivo: 'm', data: '2026-12-01', regra: '', revogado: '' };
const spec = (status = 'planned', tasks: TaskSummary[] = [], over: Partial<SpecDetail> = {}): SpecDetail => ({
  meta: { id: 'SPEC-001', title: 'S', status, type: 'feature', author: '', created_at: '', updated_at: '', refined_at: '', approved_at: '', adjustments: '' },
  path: 'p', plan: false, plan_outdated: false, markdown: '', tasks, ...over,
});

describe('specState', () => {
  it('conta as tarefas concluídas sem as canceladas', () => {
    const state = specState(spec('planned', [task('TASK-01', 'done'), task('TASK-02', 'pending'), task('TASK-03', 'cancelled')]));
    expect(state.progress).toEqual({ done: 1, total: 2, unit: 'tarefas' });
  });

  it('com tarefa bloqueada fica parado', () => {
    const state = specState(spec('planned', [task('TASK-01', 'done'), task('TASK-02', 'blocked')]));
    expect(state).toMatchObject({ nextLabel: 'Parado', next: 'TASK-02 bloqueada', blocked: true });
  });

  it('aponta a primeira tarefa aberta pela onda', () => {
    const state = specState(spec('planned', [task('TASK-02', 'pending', { wave: '2' }), task('TASK-03', 'in_progress', { wave: '1' })]));
    expect(state).toMatchObject({ nextLabel: 'Próximo passo', next: 'TASK-03 · em execução (onda 1)' });
  });

  it('com todas concluídas chega ao fim', () => {
    expect(specState(spec('planned', [task('TASK-01', 'done')]))).toMatchObject({ nextLabel: 'Fim', next: 'Todas as tarefas concluídas' });
  });

  it('sem tarefas segue o status da spec', () => {
    expect(specState(spec('draft')).next).toBe('Refinar a spec');
    expect(specState(spec('refined')).next).toBe('Aprovar a spec');
    expect(specState(spec('approved')).next).toBe('Planejar as tarefas');
    expect(specState(spec('implemented'))).toMatchObject({ nextLabel: 'Fim', next: 'Spec implementada' });
  });

  it('com evidências a conferir leva à primeira tarefa', () => {
    const state = specState(spec('planned', [task('TASK-01', 'done'), task('TASK-02', 'awaiting_review', { pending_reviews: 2 })]));
    expect(state.wait).toEqual({ label: 'Conferir 2 evidências', href: '/tarefas/SPEC-001/TASK-02#evidencias' });
  });

  it('o aval segue o estado da condução', () => {
    const active = specState(spec('planned', [], { autonomy: aval }));
    expect(active).toMatchObject({ aval: 'aval até implemented', avalOn: true });
    expect(active.status.endsWith(' · andando sozinho')).toBe(true);
    expect(specState(spec('implemented', [], { autonomy: aval })).aval).toBe('aval encerrado');
    expect(specState(spec('planned', [], { autonomy: { ...aval, revogado: '2026-12-02' } })).aval).toBe('aval revogado');
    expect(specState(spec('planned')).aval).toBe('sem aval: o agente espera você a cada portão');
  });
});
