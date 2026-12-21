import { describe, expect, it } from 'vitest';
import { isSpecDone, projectBadge, projectPhase, specsDone } from './project-status';

const PAUSED_AT = '2026-12-21T19:30:00Z';

describe('projectBadge e projectPhase', () => {
  it('RF-01: approved e clear sem pausa estão em andamento', () => {
    expect(projectPhase({ status: 'approved' })).toBe('running');
    expect(projectPhase({ status: 'clear', paused_at: '' })).toBe('running');
    expect(projectBadge({ status: 'clear' })).toEqual({ status: 'project_running', label: 'em andamento', tone: 'info' });
  });

  it('RF-02: approved e clear com pausa estão pausados', () => {
    expect(projectPhase({ status: 'approved', paused_at: PAUSED_AT })).toBe('paused');
    expect(projectBadge({ status: 'clear', paused_at: PAUSED_AT })).toEqual({ status: 'project_paused', label: 'pausado', tone: 'warning' });
  });

  it('CB-07: fora de approved e clear o selo é o do status, mesmo com a pausa gravada', () => {
    const cases = [['draft', 'rascunho'], ['proposed', 'proposto'], ['closed', 'fechado'], ['archived', 'arquivado']];
    for (const [status, label] of cases) {
      expect(projectPhase({ status, paused_at: PAUSED_AT })).toBe('other');
      expect(projectBadge({ status, paused_at: PAUSED_AT })).toEqual({ status, label, tone: projectBadge({ status }).tone });
    }
  });
});

describe('specs prontas', () => {
  it('RN-02: spec pronta é a implementada ou a arquivada', () => {
    expect(isSpecDone('implemented')).toBe(true);
    expect(isSpecDone('archived')).toBe(true);
    expect(isSpecDone('draft')).toBe(false);
    expect(isSpecDone('planned')).toBe(false);
    expect(isSpecDone('cancelled')).toBe(false);
  });

  it('RF-07: a contagem de specs prontas soma implementadas e arquivadas', () => {
    expect(specsDone([{ status: 'draft', count: 8 }, { status: 'implemented', count: 1 }, { status: 'archived', count: 7 }])).toBe(8);
    expect(specsDone([])).toBe(0);
  });
});
