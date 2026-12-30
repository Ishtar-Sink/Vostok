import { describe, expect, it } from 'vitest';
import type { OpenSpec, TaskSummary } from './api';
import { pendencyText, pendencyTone, remainingTasks, reviewsOf, specPendency, taskAction, taskPendency } from './attention';

const task = (id: string, status: string, wave = ''): TaskSummary => ({
  id,
  title: `Título ${id}`,
  status,
  wave,
  profile: '',
  persona: '',
  model: '',
  depends_on: '',
  covers: '',
  type: '',
  description: '',
});

const spec = (id: string, tasks: TaskSummary[]): OpenSpec => ({
  meta: { id, title: `Spec ${id}`, status: 'planned' } as OpenSpec['meta'],
  plan: false,
  plan_outdated: false,
  tasks,
});

describe('remainingTasks', () => {
  it('tira as tarefas concluídas', () => {
    const out = remainingTasks([spec('SPEC-001', [task('TASK-01', 'done'), task('TASK-02', 'approved')])]);
    expect(out.map((t) => t.id)).toEqual(['TASK-02']);
  });

  it('ordena por onda e deixa as sem onda por último', () => {
    const out = remainingTasks([
      spec('SPEC-001', [task('TASK-01', 'approved', '2'), task('TASK-02', 'approved', ''), task('TASK-03', 'approved', '1'), task('TASK-04', 'approved', '10')]),
    ]);
    expect(out.map((t) => t.wave)).toEqual(['1', '2', '10', '']);
  });

  it('desempata pelo ID dentro da onda', () => {
    const out = remainingTasks([spec('SPEC-001', [task('TASK-03', 'approved', '1'), task('TASK-01', 'approved', '1'), task('TASK-02', 'approved', '1')])]);
    expect(out.map((t) => t.id)).toEqual(['TASK-01', 'TASK-02', 'TASK-03']);
  });

  it('mantém a ordem das specs e põe a spec em cada tarefa', () => {
    const out = remainingTasks([spec('SPEC-002', [task('TASK-01', 'approved', '1')]), spec('SPEC-001', [task('TASK-05', 'pending', '1')])]);
    expect(out.map((t) => `${t.spec}/${t.id}`)).toEqual(['SPEC-002/TASK-01', 'SPEC-001/TASK-05']);
  });

  it('devolve vazio sem specs abertas', () => {
    expect(remainingTasks([])).toEqual([]);
  });

  it('não lista a tarefa cancelada', () => {
    const out = remainingTasks([spec('SPEC-001', [task('TASK-01', 'cancelled', '1'), task('TASK-02', 'pending', '1')])]);
    expect(out.map((t) => t.id)).toEqual(['TASK-02']);
  });
});

const pendTask = (id: string, status: string, extra: Partial<TaskSummary> = {}): TaskSummary => ({
  id,
  title: id,
  status,
  wave: '1',
  profile: 'padrao',
  persona: 'desenvolvedor',
  model: '',
  depends_on: '',
  covers: '',
  type: 'tarefa',
  description: '',
  ...extra,
});

const pendSpec = (status: string, tasks: TaskSummary[], plan = false): OpenSpec => ({
  meta: { id: 'SPEC-001', title: 'Spec', status, type: 'feature', author: '', created_at: '', updated_at: '', refined_at: '', approved_at: '', adjustments: '0' },
  plan,
  plan_outdated: false,
  tasks,
});

const counts = (a: number) => ({ a_conferir: a, nao_geradas: 0, recusadas: 0, conferidas: 0 });

describe('palavras da pendência', () => {
  it('escreve as cinco pendências com as palavras do requisito', () => {
    expect(pendencyText('blocked', 1)).toBe('1 bloqueada');
    expect(pendencyText('review', 40)).toBe('40 a conferir');
    expect(pendencyText('approval', 3)).toBe('3 aprovações');
    expect(pendencyText('running', 2)).toBe('2 em execução');
    expect(pendencyText('agent', 0)).toBe('aguarda o agente');
  });

  it('usa o singular e o plural certos', () => {
    expect(pendencyText('blocked', 2)).toBe('2 bloqueadas');
    expect(pendencyText('approval', 1)).toBe('1 aprovação');
    expect(pendencyText('review', 1)).toBe('1 a conferir');
    expect(pendencyText('agent', 5)).toBe('aguarda o agente');
  });
});

describe('pendência da tarefa', () => {
  it('escreve a pendência de cada status', () => {
    expect(taskPendency(pendTask('TASK-01', 'blocked'))).toEqual({ kind: 'blocked', count: 1, text: '1 bloqueada' });
    expect(taskPendency(pendTask('TASK-01', 'awaiting_review', { evidence_counts: counts(3) }))?.text).toBe('3 a conferir');
    expect(taskPendency(pendTask('TASK-01', 'awaiting_review', { evidence_counts: counts(0) }))?.text).toBe('aguarda o agente');
    expect(taskPendency(pendTask('TASK-01', 'awaiting_review', { pending_reviews: 2 }))?.text).toBe('2 a conferir');
    expect(taskPendency(pendTask('TASK-01', 'awaiting_review'))?.text).toBe('aguarda o agente');
    expect(taskPendency(pendTask('TASK-01', 'pending'))?.text).toBe('1 aprovação');
    expect(taskPendency(pendTask('TASK-01', 'executed'))?.text).toBe('1 aprovação');
    for (const status of ['queued', 'in_progress', 'validating']) {
      expect(taskPendency(pendTask('TASK-01', status))?.text).toBe('1 em execução');
    }
    for (const status of ['approved', 'done', 'cancelled']) {
      expect(taskPendency(pendTask('TASK-01', status))).toBeNull();
    }
  });

  it('a contagem nova de a conferir vence a antiga', () => {
    expect(reviewsOf(pendTask('TASK-01', 'awaiting_review', { evidence_counts: counts(4), pending_reviews: 9 }))).toBe(4);
  });
});

describe('pendência da spec', () => {
  const review = (id: string) => pendTask(id, 'awaiting_review', { evidence_counts: counts(10) });
  const reviews = [review('TASK-02'), review('TASK-03'), review('TASK-04')];

  it('a urgência vence a quantidade e a conferência soma as evidências', () => {
    expect(specPendency(pendSpec('planned', [pendTask('TASK-01', 'blocked'), ...reviews]))?.text).toBe('1 bloqueada');
    expect(specPendency(pendSpec('planned', reviews))?.text).toBe('30 a conferir');
  });

  it('conta as aprovações da spec e das tarefas', () => {
    expect(specPendency(pendSpec('planned', [pendTask('TASK-01', 'pending'), pendTask('TASK-02', 'pending'), pendTask('TASK-03', 'in_progress')]))?.text).toBe('2 aprovações');
    expect(specPendency(pendSpec('refined', []))?.text).toBe('1 aprovação');
    expect(specPendency(pendSpec('approved', [], true))?.text).toBe('1 aprovação');
    expect(specPendency(pendSpec('approved', [], false))).toBeNull();
    expect(specPendency(pendSpec('implemented', []))?.text).toBe('1 aprovação');
    expect(specPendency(pendSpec('refined', [pendTask('TASK-01', 'blocked')]))?.text).toBe('1 bloqueada');
  });

  it('escreve em execução, aguarda o agente e nada', () => {
    expect(specPendency(pendSpec('planned', [pendTask('TASK-01', 'in_progress'), pendTask('TASK-02', 'in_progress')]))?.text).toBe('2 em execução');
    expect(specPendency(pendSpec('planned', [pendTask('TASK-01', 'awaiting_review', { evidence_counts: counts(0) })]))?.text).toBe('aguarda o agente');
    expect(specPendency(pendSpec('planned', [pendTask('TASK-01', 'done')]))).toBeNull();
  });
});

describe('ação da tarefa', () => {
  const act = (status: string, extra: Partial<TaskSummary> = {}) => taskAction(pendTask('TASK-01', status, extra));

  it('escreve o texto e a cor de cada situação da tabela "Ação da tarefa"', () => {
    expect(act('blocked')).toEqual({ kind: 'unblock', count: 0, text: 'Destravar', cardText: 'Destravar', tone: 'danger' });
    expect(act('awaiting_review', { evidence_counts: counts(3) })).toEqual({
      kind: 'review',
      count: 3,
      text: 'Conferir 3 evidências',
      cardText: 'Conferir 3 evidências',
      tone: 'primary',
    });
    expect(act('pending')).toEqual({ kind: 'approve', count: 0, text: 'Aprovar tarefa', cardText: 'Aprovar tarefa', tone: 'primary' });
    expect(act('executed')).toEqual({ kind: 'finalize', count: 0, text: 'Finalizar tarefa', cardText: 'Finalizar tarefa', tone: 'primary' });
  });

  it('a conferência com uma evidência usa o singular e a antiga contagem ainda vale', () => {
    expect(act('awaiting_review', { evidence_counts: counts(1) }).text).toBe('Conferir 1 evidência');
    expect(act('awaiting_review', { pending_reviews: 2 }).text).toBe('Conferir 2 evidências');
  });

  it('aguardando conferência sem evidência a conferir só aparece na tabela, apagado', () => {
    expect(act('awaiting_review', { evidence_counts: counts(0) })).toEqual({ kind: 'agent', count: 0, text: 'aguarda o agente', cardText: null, tone: 'muted' });
  });

  it('as demais situações são um traço na tabela e nada no cartão', () => {
    for (const status of ['approved', 'in_progress', 'validating', 'queued', 'done', 'cancelled']) {
      expect(act(status)).toEqual({ kind: 'none', count: 0, text: '—', cardText: null, tone: 'muted' });
    }
  });

  it('a cor da pendência da spec é vermelha no bloqueio, roxa no que espera o usuário e apagada no resto', () => {
    expect([pendencyTone('blocked'), pendencyTone('review'), pendencyTone('approval')]).toEqual(['danger', 'primary', 'primary']);
    expect([pendencyTone('running'), pendencyTone('agent'), pendencyTone(null)]).toEqual(['muted', 'muted', 'muted']);
  });

  it('antes do início nada espera a conferência', () => {
    for (const status of ['pending', 'approved', 'queued']) expect(reviewsOf(pendTask('TASK-01', status, { evidence_counts: counts(1) }))).toBe(0);
    expect(reviewsOf(pendTask('TASK-01', 'in_progress', { evidence_counts: counts(1) }))).toBe(1);
  });

  it('a tarefa parada por teste bloqueado espera o usuário', () => {
    const stopped = pendTask('TASK-01', 'awaiting_review', { evidence_counts: { ...counts(0), bloqueadas: 2 } });
    expect(taskPendency(stopped)).toEqual({ kind: 'blocked', count: 1, text: '1 bloqueada' });
    expect(taskAction(stopped)).toEqual({ kind: 'unblock', count: 0, text: 'Destravar', cardText: 'Destravar', tone: 'danger' });
    const both = pendTask('TASK-01', 'awaiting_review', { evidence_counts: { ...counts(1), bloqueadas: 2 } });
    expect(taskPendency(both)?.kind).toBe('review');
    expect(taskAction(both).kind).toBe('review');
    expect(taskPendency(pendTask('TASK-01', 'done', { evidence_counts: { ...counts(0), bloqueadas: 2 } }))).toBeNull();
  });
});
