import { describe, expect, it } from 'vitest';
import type { EvidenceReview, SpecDetail, TaskDetail } from '../../shared/api';
import { taskState } from './task-state';

const review = (status: EvidenceReview['status']): EvidenceReview => ({ name: 'a', kind: 'automática', status, reason: '' });
const detail = (state: Record<string, string> = {}, reviews?: EvidenceReview[]): TaskDetail => ({
  spec: 'SPEC-001', state: { id: 'TASK-02', status: 'in_progress', ...state }, files: {}, evidence: [], reviews,
});
const spec = (autonomy: SpecDetail['autonomy'] = null): SpecDetail => ({
  meta: { id: 'SPEC-001', title: 'S', status: 'planned', type: 'feature', author: '', created_at: '', updated_at: '', refined_at: '', approved_at: '', adjustments: '' },
  path: 'p', plan: false, plan_outdated: false, markdown: '', tasks: [], autonomy,
});
const aval = { desde: 'planned', ate: 'implemented', motivo: 'm', data: '2026-12-01', regra: '', revogado: '' };

describe('taskState', () => {
  it('conta as evidências conferidas', () => {
    const state = taskState(detail({}, [review('conferida'), review('a conferir'), review('a conferir')]), null);
    expect(state.progress).toEqual({ done: 1, total: 3, unit: 'evidências conferidas' });
    expect(taskState(detail(), null).progress).toBeNull();
  });

  it('bloqueada fica parada com o motivo', () => {
    expect(taskState(detail({ status: 'blocked', waiting_reason: 'regressão' }), null)).toMatchObject({ nextLabel: 'Parado', next: 'regressão', blocked: true });
  });

  it('em espera mostra o que ela espera', () => {
    expect(taskState(detail({ waiting_on: 'TASK-01' }), null)).toMatchObject({ nextLabel: 'Parado', next: 'espera TASK-01' });
  });

  it('o próximo passo segue o status', () => {
    const next = (status: string) => taskState(detail({ status }), null).next;
    expect(next('pending')).toBe('Aprovar a tarefa');
    expect(next('approved')).toBe('Executar a tarefa');
    expect(next('in_progress')).toBe('O agente executa a tarefa');
    expect(next('awaiting_review')).toBe('Conferir as evidências');
    expect(next('executed')).toBe('Finalizar a tarefa');
    expect(taskState(detail({ status: 'done' }), null)).toMatchObject({ nextLabel: 'Fim', next: 'Tarefa concluída' });
  });

  it('com evidência a conferir oferece conferir', () => {
    const state = taskState(detail({}, [review('a conferir'), review('conferida')]), null);
    expect(state.wait).toEqual({ label: 'Conferir 1 evidência', section: 'evidencias' });
  });

  it('o aval vem da spec', () => {
    const active = taskState(detail(), spec(aval));
    expect(active).toMatchObject({ aval: 'aval da spec até implemented', avalOn: true });
    expect(active.status.endsWith(' · andando sozinho')).toBe(true);
    expect(taskState(detail(), spec()).aval).toBe('sem aval: o agente espera você a cada portão');
    expect(taskState(detail(), null).aval).toBe('sem aval: o agente espera você a cada portão');
  });
});
