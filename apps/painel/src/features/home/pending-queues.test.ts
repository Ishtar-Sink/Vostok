import { describe, expect, it } from 'vitest';
import type { OpenSpec, TaskSummary } from '../../shared/api';
import { homeGroups, waitingItems } from './pending-queues';

const task = (id: string, status: string, over: Partial<TaskSummary> = {}): TaskSummary => ({
  id,
  title: `Título ${id}`,
  status,
  wave: '1',
  profile: 'padrao',
  persona: '',
  model: '',
  depends_on: '',
  covers: '',
  type: 'tarefa',
  description: '',
  ...over,
});

const spec = (id: string, status: string, over: Partial<OpenSpec> = {}): OpenSpec => ({
  meta: { id, title: `Spec ${id}`, status, type: 'feature', author: '', created_at: '', updated_at: '2026-12-09T11:00:00Z', refined_at: '2026-12-09T10:00:00Z', approved_at: '', adjustments: '' },
  plan: false,
  plan_outdated: false,
  tasks: [],
  ...over,
});

const one = (specs: OpenSpec[]) => waitingItems(specs)[0];

describe('waitingItems', () => {
  it('spec refinada vai para Aprovar com a ação Aprovar spec', () => {
    const item = one([spec('SPEC-001', 'refined')]);
    expect(item).toMatchObject({ verb: 'approve', action: 'Aprovar spec', level: 'spec', itemId: 'SPEC-001', href: '/specs/SPEC-001', title: 'Spec SPEC-001' });
    expect(item.since).toBe('2026-12-09T10:00:00Z');
  });

  it('spec aprovada com plano vai para Aprovar com Aprovar plano', () => {
    const item = one([spec('SPEC-001', 'approved', { plan: true })]);
    expect(item).toMatchObject({ verb: 'approve', action: 'Aprovar plano', href: '/specs/SPEC-001/plano' });
    expect(one([spec('SPEC-001', 'approved', { plan: true, plan_outdated: true })]).action).toBe('Aprovar plano desatualizado');
  });

  it('spec aprovada sem plano não entra', () => {
    expect(waitingItems([spec('SPEC-001', 'approved')])).toEqual([]);
  });

  it('tarefa pendente vai para Aprovar com Aprovar tarefa', () => {
    const item = one([spec('SPEC-003', 'planned', { tasks: [task('TASK-02', 'pending')] })]);
    expect(item).toMatchObject({ verb: 'approve', action: 'Aprovar tarefa', itemId: 'SPEC-003 · TASK-02', level: 'task', href: '/tarefas/SPEC-003/TASK-02', title: 'Título TASK-02' });
    expect(one([spec('SPEC-003', 'planned', { tasks: [task('TASK-02', 'pending', { type: 'historia' })] })]).level).toBe('story');
  });

  it('tarefa aguardando conferência vai para Conferir com o número de evidências', () => {
    const action = (over: Partial<TaskSummary>) => one([spec('SPEC-003', 'planned', { tasks: [task('TASK-01', 'awaiting_review', over)] })]);
    expect(action({ pending_reviews: 2 })).toMatchObject({ verb: 'review', action: 'Conferir', evidences: 2, href: '/conferir?spec=SPEC-003&tarefa=TASK-01' });
    expect(action({ pending_reviews: 1 })).toMatchObject({ action: 'Conferir', evidences: 1 });
  });

  it('tarefa aguardando conferência sem evidência a conferir não entra', () => {
    const items = (over: Partial<TaskSummary>) => waitingItems([spec('SPEC-003', 'planned', { tasks: [task('TASK-01', 'awaiting_review', over)] })]);
    expect(items({})).toEqual([]);
    expect(items({ pending_reviews: 0 })).toEqual([]);
  });

  it('tarefa bloqueada vai para Destravar com o motivo', () => {
    const action = (over: Partial<TaskSummary>) => one([spec('SPEC-003', 'planned', { tasks: [task('TASK-02', 'blocked', over)] })]);
    expect(action({ waiting_reason: 'aguarda a TASK-01' })).toMatchObject({ verb: 'unblock', action: 'Destravar', note: 'aguarda a TASK-01' });
    expect(action({}).note).toBeUndefined();
  });

  it('a tarefa leva a data de entrada no status e some sem registro', () => {
    const since = (over: Partial<TaskSummary>) => one([spec('SPEC-003', 'planned', { tasks: [task('TASK-02', 'pending', over)] })]).since;
    expect(since({ status_since: '2026-12-01T10:00:00Z' })).toBe('2026-12-01T10:00:00Z');
    expect(since({ status_since: '' })).toBeUndefined();
    expect(since({})).toBeUndefined();
  });

  it('tarefa executada e spec implementada vão para Aprovar com Finalizar', () => {
    const items = waitingItems([spec('SPEC-002', 'implemented'), spec('SPEC-003', 'planned', { tasks: [task('TASK-03', 'executed')] })]);
    expect(items.map((item) => [item.verb, item.action])).toEqual([
      ['approve', 'Finalizar tarefa'],
      ['approve', 'Finalizar spec'],
    ]);
    expect(items[1].since).toBe('2026-12-09T11:00:00Z');
  });

  it('o que não é do usuário não entra', () => {
    const tasks = ['done', 'cancelled', 'in_progress', 'queued', 'validating'].map((status, index) => task(`TASK-0${String(index + 1)}`, status));
    expect(waitingItems([spec('SPEC-001', 'draft'), spec('SPEC-002', 'planned', { tasks })])).toEqual([]);
  });

  it('sem specs devolve lista vazia', () => {
    expect(waitingItems([])).toEqual([]);
  });
});

const actions = (specs: OpenSpec[], id: string) =>
  homeGroups(specs)
    .find((group) => group.id === id)
    ?.items.map((item) => item.action);

describe('homeGroups', () => {
  it('devolve sempre os três grupos, na ordem fixa', () => {
    const groups = homeGroups([]);
    expect(groups.map((group) => [group.id, group.label])).toEqual([
      ['attention', 'Bloqueios e conferências'],
      ['approvals', 'Aprovações'],
      ['running', 'Em execução'],
    ]);
    expect(groups.map((group) => group.items)).toEqual([[], [], []]);
  });

  it('Bloqueios e conferências traz as bloqueadas antes das a conferir', () => {
    const specs = [spec('SPEC-003', 'planned', { tasks: [task('TASK-01', 'awaiting_review', { pending_reviews: 2 }), task('TASK-02', 'blocked')] })];
    expect(actions(specs, 'attention')).toEqual(['Destravar', 'Conferir']);
  });

  it('Aprovações traz o que espera aprovação ou finalização', () => {
    const specs = [spec('SPEC-001', 'refined'), spec('SPEC-003', 'planned', { tasks: [task('TASK-01', 'pending'), task('TASK-02', 'executed')] })];
    expect(actions(specs, 'approvals')).toEqual(['Finalizar tarefas', 'Aprovar spec', 'Aprovar tarefas']);
    expect(actions(specs, 'attention')).toEqual([]);
    expect(actions(specs, 'running')).toEqual([]);
  });

  it('Aprovações vem na ordem finalizar spec, finalizar tarefas, aprovar plano, aprovar spec e aprovar tarefas', () => {
    const specs = [
      spec('SPEC-001', 'refined'),
      spec('SPEC-002', 'approved', { plan: true }),
      spec('SPEC-003', 'planned', { tasks: [task('TASK-01', 'pending'), task('TASK-02', 'executed'), task('TASK-03', 'pending')] }),
      spec('SPEC-004', 'implemented'),
    ];
    expect(actions(specs, 'approvals')).toEqual(['Finalizar spec', 'Finalizar tarefas', 'Aprovar plano', 'Aprovar spec', 'Aprovar tarefas']);
  });

  it('a tarefa aguardando conferência sem evidência a conferir vai para Em execução como Aguarda o agente', () => {
    const specs = [
      spec('SPEC-003', 'planned', {
        tasks: [task('TASK-01', 'awaiting_review', { pending_reviews: 2 }), task('TASK-02', 'awaiting_review', { pending_reviews: 0 }), task('TASK-03', 'awaiting_review'), task('TASK-04', 'in_progress')],
      }),
    ];
    expect(actions(specs, 'attention')).toEqual(['Conferir']);
    const running = homeGroups(specs)[2];
    expect(running.items.map((item) => [item.action, item.verb, item.href, item.quantity])).toEqual([['Em execução', 'run', '/specs/SPEC-003', '3 tarefas']]);
    expect(waitingItems(specs).map((item) => item.action)).toEqual(['Conferir']);
  });

  const RUNNING_FIXTURE = [
    spec('SPEC-004', 'planned', {
      tasks: ['queued', 'in_progress', 'validating', 'pending', 'done'].map((status, index) => task(`TASK-0${String(index + 1)}`, status)),
    }),
  ];

  it('Em execução traz uma linha por spec com tarefa queued, in_progress ou validating', () => {
    const running = homeGroups(RUNNING_FIXTURE)[2];
    expect(running.items.map((item) => [item.action, item.verb, item.href, item.quantity])).toEqual([['Em execução', 'run', '/specs/SPEC-004', '3 tarefas']]);
  });

  it('a tarefa em execução não conta como pendência', () => {
    const items = waitingItems(RUNNING_FIXTURE);
    expect(items.map((item) => item.action)).toEqual(['Aprovar tarefa']);
    expect(items.filter((item) => item.verb === 'run')).toEqual([]);
  });

  it('tarefas da mesma spec com a mesma ação viram uma linha da spec com a quantidade', () => {
    const approvals = (status: string) => homeGroups([spec('SPEC-060', 'planned', { tasks: [task('TASK-01', status), task('TASK-02', status)] })])[1].items;
    expect(approvals('pending')).toMatchObject([{ action: 'Aprovar tarefas', level: 'spec', itemId: 'SPEC-060', quantity: '2 tarefas', href: '/specs/SPEC-060' }]);
    expect(approvals('executed')[0].action).toBe('Finalizar tarefas');
  });

  it('a tarefa sozinha na spec também vira linha da spec, com 1 tarefa', () => {
    const items = homeGroups([spec('SPEC-060', 'planned', { tasks: [task('TASK-01', 'pending'), task('TASK-02', 'executed')] })])[1].items;
    expect(items).toMatchObject([
      { action: 'Finalizar tarefas', level: 'spec', itemId: 'SPEC-060', quantity: '1 tarefa', href: '/specs/SPEC-060' },
      { action: 'Aprovar tarefas', level: 'spec', itemId: 'SPEC-060', quantity: '1 tarefa', href: '/specs/SPEC-060' },
    ]);
  });

  it('a conferência traz as evidências a conferir da tarefa', () => {
    const counts = { a_conferir: 5, nao_geradas: 0, recusadas: 0, conferidas: 0 };
    const specs = [spec('SPEC-003', 'planned', { tasks: [task('TASK-01', 'awaiting_review', { pending_reviews: 2 }), task('TASK-02', 'awaiting_review', { evidence_counts: counts })] })];
    expect(homeGroups(specs)[0].items.map((item) => item.evidences)).toEqual([2, 5]);
  });

  it('Em execução mostra Aguarda o agente só quando a spec não tem tarefa em execução', () => {
    const specs = [
      spec('SPEC-001', 'planned', { tasks: [task('TASK-01', 'awaiting_review')] }),
      spec('SPEC-002', 'planned', { tasks: [task('TASK-01', 'in_progress'), task('TASK-02', 'awaiting_review')] }),
    ];
    expect(homeGroups(specs)[2].items.map((item) => [item.action, item.quantity])).toEqual([
      ['Aguarda o agente', '1 tarefa'],
      ['Em execução', '2 tarefas'],
    ]);
  });

  it('a tarefa parada por teste bloqueado espera o usuário', () => {
    const stopped = (bloqueadas: number) => task('TASK-01', 'awaiting_review', { evidence_counts: { a_conferir: 0, nao_geradas: 0, recusadas: 0, conferidas: 1, bloqueadas } });
    const groups = homeGroups([spec('SPEC-003', 'planned', { tasks: [stopped(1)] })]);
    expect(groups[0].items).toMatchObject([{ verb: 'unblock', action: 'Destravar', href: '/tarefas/SPEC-003/TASK-01', note: '1 teste manual bloqueado' }]);
    expect(groups[2].items).toEqual([]);
    expect(one([spec('SPEC-003', 'planned', { tasks: [stopped(2)] })]).note).toBe('2 testes manuais bloqueados');
  });
});
