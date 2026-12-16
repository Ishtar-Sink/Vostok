import { describe, expect, it } from 'vitest';
import type { SpecDetail, TaskSummary } from '../../shared/api';
import { specNotices, specState } from './spec-state';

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

  it('com evidências a conferir abre a conferência da spec', () => {
    const state = specState(spec('planned', [task('TASK-01', 'done'), task('TASK-02', 'awaiting_review', { pending_reviews: 2 })]));
    expect(state.wait).toEqual({ label: 'Conferir 2 evidências', href: '/conferir?spec=SPEC-001' });
  });

  it('com evidências a conferir fora da fila leva à tarefa', () => {
    const state = specState(spec('planned', [task('TASK-01', 'in_progress', { pending_reviews: 1 })]));
    expect(state.wait).toEqual({ label: 'Conferir 1 evidência', href: '/tarefas/SPEC-001/TASK-01#evidencias' });
  });

  it('o aval segue o estado da condução', () => {
    const active = specState(spec('planned', [], { autonomy: aval }));
    expect(active).toMatchObject({ aval: 'aval até implemented', avalOn: true });
    expect(active.status.endsWith(' · condução autônoma')).toBe(true);
    expect(specState(spec('implemented', [], { autonomy: aval })).aval).toBe('aval encerrado');
    expect(specState(spec('planned', [], { autonomy: { ...aval, revogado: '2026-12-02' } })).aval).toBe('aval revogado');
    expect(specState(spec('planned')).aval).toBe('sem aval: confirmação a cada portão');
  });

  it('a spec a aprovar diz que a ação é feita no chat', () => {
    expect(specState(spec('refined'))).toMatchObject({ pendency: '1 aprovação', pendencyNotes: ['Ação feita no chat do agente.'], wait: null });
    expect(specState(spec('planned', [task('TASK-01', 'pending')])).pendencyNotes).toEqual(['Ação feita no chat do agente.']);
    expect(specState(spec('planned', [task('TASK-01', 'in_progress')])).pendencyNotes).toBeUndefined();
  });

  it('o rascunho diz que falta o refinamento', () => {
    expect(specState(spec('draft'))).toMatchObject({ status: 'Rascunho, sem refinamento', next: 'Refinar a spec' });
    expect(specState(spec('refined')).status).toBe('Refinada');
  });

  it('a pendência da spec usa as palavras de todo lugar', () => {
    expect(specState(spec('planned', [task('TASK-01', 'blocked')])).pendency).toBe('1 bloqueada');
    const counts = (a_conferir: number) => ({ a_conferir, nao_geradas: 0, recusadas: 0, conferidas: 0 });
    const reviewing = specState(spec('planned', [
      task('TASK-01', 'awaiting_review', { evidence_counts: counts(2) }),
      task('TASK-02', 'awaiting_review', { evidence_counts: counts(1) }),
    ]));
    expect(reviewing.pendency).toBe('3 a conferir');
    expect(reviewing.wait?.label).toBe('Conferir 3 evidências');
    expect(specState(spec('planned', [task('TASK-01', 'done')])).pendency).toBe('');
  });

  it('o aviso de plano desatualizado só aparece com plano e plano desatualizado', () => {
    const notice = [{ tone: 'warning', title: 'Plano desatualizado', text: 'A spec mudou depois do plano.' }];
    expect(specNotices({ plan: true, plan_outdated: true })).toEqual(notice);
    expect(specNotices({ plan: true, plan_outdated: false })).toEqual([]);
    expect(specNotices({ plan: false, plan_outdated: true })).toEqual([]);
    expect(specNotices({ plan: false, plan_outdated: false })).toEqual([]);
  });

  const LONG_REASON = 'aguarda a revisão do contrato de pagamentos, que o time ainda não respondeu ao pedido feito na semana passada';

  it('com tarefa bloqueada a pendência traz o motivo inteiro e o botão Abrir da tarefa', () => {
    const state = specState(spec('planned', [task('TASK-01', 'blocked', { waiting_reason: LONG_REASON })]));
    expect(state.open).toEqual({ label: 'Abrir TASK-01', href: '/tarefas/SPEC-001/TASK-01' });
    expect(state.pendencyNotes).toEqual([LONG_REASON]);
    expect(state.pendency).toBe('1 bloqueada');
  });

  it('com duas tarefas bloqueadas usa a primeira na ordem das ondas, e a pendência conta as duas', () => {
    const state = specState(spec('planned', [
      task('TASK-01', 'blocked', { wave: '2', waiting_reason: 'motivo da onda 2' }),
      task('TASK-02', 'blocked', { wave: '1', waiting_reason: 'motivo da onda 1' }),
    ]));
    expect(state.open).toEqual({ label: 'Abrir TASK-02', href: '/tarefas/SPEC-001/TASK-02' });
    expect(state.pendencyNotes).toEqual(['motivo da onda 1']);
    expect(state.next).toBe('TASK-02 bloqueada');
    expect(state.pendency).toBe('2 bloqueadas');
  });

  it('com bloqueio e evidências a conferir o Conferir continua em wait, ao lado do Abrir', () => {
    const state = specState(spec('planned', [
      task('TASK-01', 'blocked'),
      task('TASK-02', 'awaiting_review', { pending_reviews: 2 }),
    ]));
    expect(state.open?.label).toBe('Abrir TASK-01');
    expect(state.wait).toEqual({ label: 'Conferir 2 evidências', href: '/conferir?spec=SPEC-001' });
  });

  it('bloqueada sem motivo não traz frase, e sem bloqueada não traz o botão Abrir', () => {
    expect(specState(spec('planned', [task('TASK-01', 'blocked')])).pendencyNotes).toBeUndefined();
    const free = specState(spec('planned', [task('TASK-01', 'in_progress')]));
    expect(free.open).toBeUndefined();
    expect(free.pendencyNotes).toBeUndefined();
  });
});
