import { describe, expect, it } from 'vitest';
import type { EvidenceReview, SpecDetail, TaskDetail } from '../../shared/api';
import { evidenceCounts, taskNotices, taskState } from './task-state';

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
    expect(next('awaiting_review')).toBe('O agente continua a tarefa');
    expect(taskState(detail({ status: 'awaiting_review' }, [review('a conferir')]), null).next).toBe('Conferir as evidências');
    expect(next('executed')).toBe('Finalizar a tarefa');
    expect(taskState(detail({ status: 'done' }), null)).toMatchObject({ nextLabel: 'Fim', next: 'Tarefa concluída' });
  });

  it('com evidência a conferir oferece conferir', () => {
    const state = taskState(detail({}, [review('a conferir'), review('conferida')]), null);
    expect(state.wait).toEqual({ label: 'Conferir 1 evidência', section: 'evidencias' });
  });

  it('antes do início o teste manual que falta não oferece conferir', () => {
    for (const status of ['pending', 'approved', 'queued']) expect(taskState(detail({ status }, [review('falta testar')]), null).wait).toBeNull();
    expect(taskState(detail({}, [review('falta testar')]), null).wait).toEqual({ label: 'Conferir 1 evidência', section: 'evidencias' });
  });

  it('aguardando conferência abre a conferência da tarefa', () => {
    const state = taskState(detail({ status: 'awaiting_review' }, [review('a conferir')]), null);
    expect(state.wait).toEqual({ label: 'Conferir 1 evidência', href: '/conferir?spec=SPEC-001&tarefa=TASK-02' });
    expect(taskState(detail({ status: 'awaiting_review' }, [review('conferida')]), null).wait).toBeNull();
  });

  it('o aval vem da spec', () => {
    const active = taskState(detail(), spec(aval));
    expect(active).toMatchObject({ aval: 'aval da spec até implemented', avalOn: true });
    expect(active.status.endsWith(' · condução autônoma')).toBe(true);
    expect(taskState(detail(), spec()).aval).toBe('sem aval: confirmação a cada portão');
    expect(taskState(detail(), null).aval).toBe('sem aval: confirmação a cada portão');
  });

  it('a pendência da tarefa usa as palavras de todo lugar', () => {
    const pendency = (status: string, reviews?: EvidenceReview[]) => taskState(detail({ status }, reviews), null).pendency;
    expect(pendency('blocked')).toBe('1 bloqueada');
    expect(pendency('awaiting_review', [review('a conferir'), review('a conferir')])).toBe('2 a conferir');
    expect(pendency('pending')).toBe('1 aprovação');
    expect(pendency('in_progress')).toBe('1 em execução');
    expect(pendency('awaiting_review', [review('conferida')])).toBe('aguarda o agente');
    expect(pendency('done')).toBe('');
  });

  it('aguardando com tudo conferido diz conferi e oferece copiar a frase', () => {
    const state = taskState(detail({ status: 'awaiting_review' }, [review('conferida')]), null);
    expect(state.pendencyNotes).toEqual(['Evidências conferidas. A finalização começa com “conferi” no chat.']);
    expect(state.copy).toBe('conferi');
    expect(state.wait).toBeNull();
  });

  it('aguardando com evidência não gerada diz quantas e não oferece conferir', () => {
    const two = taskState(detail({ status: 'awaiting_review' }, [review('não gerada'), review('não gerada')]), null);
    expect(two.pendencyNotes).toEqual(['Sem evidência a conferir: 2 evidências não geradas.']);
    expect(two.copy).toBeUndefined();
    expect(two.wait).toBeNull();
    const one = taskState(detail({ status: 'awaiting_review' }, [review('não gerada')]), null);
    expect(one.pendencyNotes).toEqual(['Sem evidência a conferir: 1 evidência não gerada.']);
  });

  it('aguardando com evidência recusada diz que a correção começa pelo chat', () => {
    const one = taskState(detail({ status: 'awaiting_review' }, [review('recusada')]), null);
    expect(one.pendencyNotes).toEqual(['1 evidência recusada. A correção começa com “conferi” no chat.']);
    expect(one.copy).toBe('conferi');
    const two = taskState(detail({ status: 'awaiting_review' }, [review('recusada'), review('recusada')]), null);
    expect(two.pendencyNotes).toEqual(['2 evidências recusadas. A correção começa com “conferi” no chat.']);
  });

  it('aguardando sem evidência a conferir diz isso no estado', () => {
    const status = (reviews: EvidenceReview[]) => taskState(detail({ status: 'awaiting_review' }, reviews), null).status;
    expect(status([review('conferida')])).toBe('Aguardando conferência, sem evidência a conferir');
    expect(status([review('não gerada')])).toBe('Aguardando conferência, sem evidência a conferir');
    expect(status([review('recusada')])).toBe('Aguardando conferência, sem evidência a conferir');
    expect(status([review('a conferir')])).toBe('Aguardando conferência');
  });

  it('a conferir diz que a finalização depende da conferência, e a aprovação, que a ação é no chat', () => {
    const notes = (status: string, reviews?: EvidenceReview[]) => taskState(detail({ status }, reviews), null).pendencyNotes;
    expect(notes('awaiting_review', [review('a conferir')])).toEqual(['A finalização depende da conferência.']);
    expect(notes('pending')).toEqual(['Ação feita no chat do agente.']);
    expect(notes('executed')).toEqual(['Ação feita no chat do agente.']);
    expect(notes('in_progress')).toEqual([]);
  });

  it('os avisos da tarefa bloqueada e da em espera', () => {
    expect(taskNotices({ status: 'blocked', waiting_reason: 'regressão' })).toEqual([{ tone: 'warning', title: 'Bloqueada', text: 'regressão' }]);
    expect(taskNotices({ status: 'blocked' })).toEqual([{ tone: 'warning', title: 'Bloqueada', text: 'A tarefa está bloqueada.' }]);
    expect(taskNotices({ status: 'pending', waiting_on: '[TASK-03]', waiting_reason: 'motivo' })).toEqual([{ tone: 'info', title: 'Em espera', text: 'Espera TASK-03: motivo' }]);
    expect(taskNotices({ status: 'pending', waiting_on: '[TASK-03]' })).toEqual([{ tone: 'info', title: 'Em espera', text: 'Espera TASK-03' }]);
    expect(taskNotices({ status: 'pending' })).toEqual([]);
    expect(taskNotices({ status: 'blocked', waiting_on: '[TASK-03]' }).map((notice) => notice.title)).toEqual(['Bloqueada']);
  });

  it('evidenceCounts usa o evidence_counts da CLI e, sem ele, conta pelas evidências', () => {
    const counts = { a_conferir: 3, nao_geradas: 0, recusadas: 1, conferidas: 2 };
    expect(evidenceCounts({ ...detail(), evidence_counts: counts })).toEqual(counts);
    expect(evidenceCounts(detail({}, [review('conferida'), review('recusada'), review('não gerada'), review('a conferir')]))).toEqual({ a_conferir: 1, nao_geradas: 1, recusadas: 1, conferidas: 1 });
  });

  it('com teste bloqueado diz como a tarefa volta a andar', () => {
    const waiting = (...statuses: EvidenceReview['status'][]) => taskState(detail({ status: 'awaiting_review' }, statuses.map(review)), null);
    expect(waiting('bloqueada', 'conferida')).toMatchObject({
      next: 'Retirar o bloqueio do teste manual',
      pendency: '1 bloqueada',
      pendencyNotes: ['1 teste manual bloqueado. O teste volta depois de retirar o bloqueio.'],
      wait: null,
    });
    expect(waiting('bloqueada', 'bloqueada').pendencyNotes).toEqual(['2 testes manuais bloqueados. O teste volta depois de retirar o bloqueio.']);
    expect(waiting('bloqueada', 'recusada').pendencyNotes).toEqual(['1 evidência recusada. A correção começa com “conferi” no chat.']);
    expect(waiting('bloqueada', 'falta testar')).toMatchObject({ next: 'Conferir as evidências', pendency: '1 a conferir' });
  });
});
