import { describe, expect, it } from 'vitest';
import type { ProjectDetail } from '../../shared/api';
import { groupByWave, projectState } from './project-state';

const child = (id: string, status: string) => ({ id, title: id, status, tasks_done: 0, tasks_total: 0 });
const aval = { desde: 'clear', ate: 'implemented', motivo: 'm', data: '2026-12-01', correlation_hash: '', children_hash: '', revogado: '' };
const project = (over: Partial<ProjectDetail> = {}): ProjectDetail => ({
  meta: { id: 'PRJ-001', title: 'Loja', status: 'clear', created_at: '', research: '', research_reason: '' },
  path: 'p', archived: false, brief: '', children: [], by_status: [], tasks_done: 0, tasks_total: 0, waves: [], pendencies: [], loops: [], autonomy: null,
  ...over,
});

describe('projectState', () => {
  it('conta as specs implementadas ou arquivadas como filhos concluídos', () => {
    const state = projectState(project({ children: [child('SPEC-101', 'implemented'), child('SPEC-102', 'archived'), child('SPEC-103', 'draft')] }));
    expect(state.progress).toEqual({ done: 2, total: 3, unit: 'specs concluídas' });
  });

  it('sem filhas não mostra progresso', () => {
    expect(projectState(project()).progress).toBeNull();
  });

  it('com pendências fica parado e oferece ver as pendências', () => {
    const two = projectState(project({ pendencies: ['a', 'b'] }));
    expect(two).toMatchObject({ nextLabel: 'Parado', next: '2 pendências abertas', wait: { label: 'Ver 2 pendências', section: 'pendencias' } });
    const one = projectState(project({ pendencies: ['a'] }));
    expect(one).toMatchObject({ next: '1 pendência aberta', wait: { label: 'Ver 1 pendência' } });
  });

  it('sem pendências aponta a primeira filha aberta', () => {
    const state = projectState(project({ children: [child('SPEC-101', 'implemented'), child('SPEC-102', 'approved')] }));
    expect(state).toMatchObject({ nextLabel: 'Próximo passo', next: 'SPEC-102 · aprovada', wait: null });
  });

  it('com todas as filhas implementadas chega ao fim', () => {
    const state = projectState(project({ children: [child('SPEC-101', 'implemented')] }));
    expect(state).toMatchObject({ nextLabel: 'Fim', next: 'Todas as specs filhas implementadas' });
  });

  it('com aval ativo diz até onde e anda sozinho', () => {
    const state = projectState(project({ autonomy: aval }));
    expect(state).toMatchObject({ aval: 'aval até implemented', avalOn: true });
    expect(state.status.endsWith(' · condução autônoma')).toBe(true);
  });

  it('RF-01: a faixa diz em andamento no projeto sem pausa', () => {
    expect(projectState(project()).status).toBe('em andamento');
    expect(projectState(project({ autonomy: aval })).status).toBe('em andamento · condução autônoma');
  });

  it('RF-02: a faixa diz pausado e o motivo', () => {
    const paused = project({ meta: { ...project().meta, status: 'approved', paused_at: '2026-12-21T19:30:00Z', paused_reason: 'prioridade mudou' } });
    expect(projectState(paused).status).toBe('pausado: prioridade mudou');
  });

  it('CB-07: a faixa do projeto fechado com a pausa gravada diz fechado', () => {
    const closed = project({ meta: { ...project().meta, status: 'closed', paused_at: '2026-12-21T19:30:00Z', paused_reason: 'prioridade mudou' } });
    expect(projectState(closed).status).toBe('fechado');
  });

  it('com aval revogado ou sem aval avisa', () => {
    expect(projectState(project({ autonomy: { ...aval, revogado: '2026-12-02' } })).aval).toBe('aval revogado');
    expect(projectState(project()).aval).toBe('sem aval: confirmação a cada portão');
  });

  it('a célula Pendência do projeto fica só com o botão', () => {
    const withPendencies = projectState(project({ pendencies: ['a', 'b'] }));
    expect(withPendencies.pendency).toBe('');
    expect(withPendencies.wait?.label).toBe('Ver 2 pendências');
    const clean = projectState(project());
    expect(clean.pendency).toBe('');
    expect(clean.wait).toBeNull();
  });
});

describe('groupByWave', () => {
  const plain = (id: string) => ({ id, title: id, status: 'draft', tasks_done: 0, tasks_total: 0 });
  const wave = (number: number, ...specs: string[]) => ({ wave: number, specs: specs.map((spec) => ({ proposed: `P-${spec}`, title: spec, spec, status: '' })) });

  it('agrupa as specs pela onda da decomposição e deixa as sem onda por último', () => {
    expect(groupByWave([plain('A'), plain('B'), plain('C')], [wave(1, 'A'), wave(2, 'C')])).toEqual([
      { title: 'Onda 1', children: [plain('A')] },
      { title: 'Onda 2', children: [plain('C')] },
      { title: 'Sem onda', children: [plain('B')] },
    ]);
  });

  it('a onda sem spec criada não aparece', () => {
    expect(groupByWave([plain('A')], [wave(1, 'A'), wave(2)])).toEqual([{ title: 'Onda 1', children: [plain('A')] }]);
  });

  it('sem nenhuma spec numa onda devolve um grupo sem título', () => {
    expect(groupByWave([plain('A')], [])).toEqual([{ title: '', children: [plain('A')] }]);
    expect(groupByWave([], [wave(1, 'A')])).toEqual([]);
  });
});
