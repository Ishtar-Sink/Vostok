import { describe, expect, it } from 'vitest';
import type { OpenSpec } from '../../shared/api';
import type { StoryState, StorySummary } from '../../shared/story-api';
import { homeGroups, waitingItems } from './pending-queues';
import { storyItems } from './story-queue';

const story = (id: string, state: StoryState): StorySummary => ({ id, title: `Título ${id}`, state, order: 1, done: 1, total: 1, depends_on: [], current: false });
const spec = (id: string, status: string, stories?: StorySummary[]): OpenSpec => ({
  meta: { id, title: `Spec ${id}`, status, type: 'feature', author: '', created_at: '', updated_at: '', refined_at: '', approved_at: '', adjustments: '' },
  plan: false,
  plan_outdated: false,
  tasks: [],
  stories,
});

describe('histórias em Para você', () => {
  it('a história pronta entra em Aprovações com o link da página', () => {
    const specs = [spec('SPEC-003', 'refined'), spec('SPEC-001', 'planned', [story('STO-01', 'ready')]), spec('SPEC-002', 'implemented')];
    const approvals = homeGroups(specs).find((group) => group.id === 'approvals')?.items ?? [];
    expect(approvals.map((item) => [item.action, item.itemId])).toEqual([['Finalizar spec', 'SPEC-002'], ['Aceitar história', 'SPEC-001 · STO-01'], ['Aprovar spec', 'SPEC-003']]);
    expect(approvals[1]).toMatchObject({ verb: 'approve', level: 'story', title: 'Título STO-01', href: '/historias/SPEC-001/STO-01' });
  });

  it('história em outro estado não entra', () => {
    const states: StoryState[] = ['planned', 'held', 'in_progress', 'rejected', 'accepted', 'cancelled'];
    expect(storyItems([spec('SPEC-001', 'planned', states.map((state, index) => story(`STO-0${String(index + 1)}`, state))), spec('SPEC-002', 'planned')])).toEqual([]);
  });

  it('a história pronta conta no total de pendências', () => {
    const specs = [spec('SPEC-001', 'planned', [story('STO-01', 'ready'), story('STO-02', 'held')]), spec('SPEC-002', 'planned', [story('STO-01', 'ready')])];
    const items = waitingItems(specs);
    expect(items).toHaveLength(2);
    expect(new Set(items.map((item) => item.key)).size).toBe(2);
  });
});
