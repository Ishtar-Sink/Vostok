import { describe, expect, it } from 'vitest';
import type { OpenSpec } from '../../shared/api';
import { homeSummary } from './home-summary';
import { homeGroups } from './pending-queues';

const spec = (id: string, status: string): OpenSpec => ({
  meta: { id, title: `Spec ${id}`, status, type: 'feature', author: '', created_at: '', updated_at: '2026-12-09T11:00:00Z', refined_at: '2026-12-09T10:00:00Z', approved_at: '', adjustments: '' },
  plan: false,
  plan_outdated: false,
  tasks: [],
});

const approvals = (specs: OpenSpec[], escopos: { escopo: string; titulo: string; abertas: number }[]) =>
  homeGroups(specs, escopos).find((group) => group.id === 'approvals')!.items;

describe('linhas Responder', () => {
  it('Responder entra em Aprovações com o ID, o título, a contagem e o endereço do formulário', () => {
    const items = approvals([spec('SPEC-001', 'refined')], [{ escopo: 'SPEC-001', titulo: 'Painel novo', abertas: 4 }]);
    expect(items.find((item) => item.action === 'Responder')).toMatchObject({
      action: 'Responder',
      verb: 'approve',
      level: 'spec',
      itemId: 'SPEC-001',
      title: 'Painel novo',
      href: '/refinar/SPEC-001',
      questions: 4,
    });
  });

  it('o escopo de projeto usa o nível Projeto e leva a /refinar/PRJ-001', () => {
    const [item] = approvals([], [{ escopo: 'PRJ-001', titulo: 'Loja', abertas: 1 }]);
    expect(item).toMatchObject({ level: 'project', itemId: 'PRJ-001', href: '/refinar/PRJ-001' });
  });

  it('Responder vem antes das demais aprovações', () => {
    const specs = [spec('SPEC-002', 'refined'), spec('SPEC-003', 'implemented')];
    const items = approvals(specs, [{ escopo: 'SPEC-001', titulo: 'Painel novo', abertas: 2 }]);
    expect(items[0].action).toBe('Responder');
    expect(items).toHaveLength(3);
  });

  it('escopo sem perguntas em aberto não gera linha', () => {
    expect(approvals([], [{ escopo: 'SPEC-001', titulo: 'Painel novo', abertas: 0 }])).toEqual([]);
  });

  it('a linha de perguntas vale uma pendência no resumo, e não as N perguntas', () => {
    const groups = homeGroups([], [{ escopo: 'SPEC-001', titulo: 'Painel novo', abertas: 4 }]);
    const [attention, approval] = [groups[0], groups[1]];
    expect(homeSummary(attention.items, approval.items).total).toBe(1);
  });

  it('sem a lista de escopos o Início segue como antes', () => {
    const specs = [spec('SPEC-001', 'refined')];
    expect(homeGroups(specs)).toEqual(homeGroups(specs, []));
  });
});
