import { describe, expect, it } from 'vitest';
import { WORK_STATES, DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { overview, projects } from './work-andamento-fixture';
import { buildWork, progressText, stateCounts } from './work-rows';

const ids = (rows: { id: string }[]) => rows.map((row) => row.id);
const params = (over: Partial<WorkParams> = {}): WorkParams => ({ ...DEFAULT_WORK_PARAMS, ...over });
const build = (over: Partial<WorkParams> = {}) => buildWork(projects, overview, params(over));
const rootOf = (work: ReturnType<typeof build>, id: string) => work.roots.find((row) => row.id === id);

describe('Em andamento no Trabalho', () => {
  it('CT-01: o projeto só com rascunhos e arquivadas aparece em Em andamento com o selo e os rascunhos', () => {
    const only = buildWork([projects[0]], { ...overview, specs: [overview.specs[0]], archived: [overview.archived[0]] }, params());
    expect(ids(only.childrenOf('PRJ-001'))).toEqual(['SPEC-001']);
    expect(rootOf(only, 'PRJ-001')?.statusLabel).toBe('em andamento');
  });

  it('RF-03: Em andamento traz os rascunhos e as specs por fazer do projeto em andamento, sem arquivadas nem canceladas', () => {
    expect(ids(build().list)).toEqual(['SPEC-001', 'SPEC-002', 'SPEC-006']);
    expect(ids(build().childrenOf('PRJ-001'))).toEqual(['SPEC-001', 'SPEC-002']);
  });

  it('CT-02: o projeto em andamento com todas as specs arquivadas aparece sem filhos e com o progresso cheio', () => {
    expect(ids(build().roots)).toEqual(['PRJ-001', 'PRJ-002', 'PRJ-003', 'sem-projeto']);
    const blog = rootOf(build(), 'PRJ-002');
    expect(blog?.hasChildren).toBe(false);
    expect(blog?.done).toBe(16);
    expect(blog?.total).toBe(16);
    expect(blog && progressText(blog)).toBe('16 de 16 specs');
    expect(build().childrenOf('PRJ-002')).toEqual([]);
  });

  it('CB-02: o projeto em andamento sem spec mostra sem specs e sem anel', () => {
    const news = rootOf(build(), 'PRJ-003');
    expect(news?.total).toBe(0);
    expect(news && progressText(news)).toBe('sem specs');
    expect(news?.statusLabel).toBe('em andamento');
  });

  it('RF-05: o projeto pausado e as specs dele ficam fora de Em andamento e continuam em Todas com o selo pausado', () => {
    expect(ids(build().roots)).not.toContain('PRJ-004');
    expect(ids(build().list)).not.toContain('SPEC-003');
    expect(ids(build().list)).not.toContain('SPEC-004');
    const all = build({ state: 'todas' });
    expect(rootOf(all, 'PRJ-004')?.statusLabel).toBe('pausado');
    expect(ids(all.childrenOf('PRJ-004'))).toEqual(['SPEC-003', 'SPEC-004']);
    expect(ids(all.roots)).not.toContain('PRJ-003');
  });

  it('RN-06: o rascunho sem projeto só aparece em Rascunhos', () => {
    expect(ids(build({ state: 'rascunhos' }).list)).toEqual(['SPEC-001', 'SPEC-003', 'SPEC-005']);
    expect(ids(build().list)).not.toContain('SPEC-005');
    expect(ids(build().childrenOf('sem-projeto'))).toEqual(['SPEC-006']);
  });

  it('CB-03: a busca acha a spec do projeto pausado e a pendência esconde o projeto sem spec', () => {
    const found = build({ search: 'SPEC-003' });
    expect(ids(found.list)).toEqual(['SPEC-003']);
    expect(ids(found.roots)).toEqual(['PRJ-004']);
    const pending = ids(build({ pending: true }).roots);
    expect(pending).not.toContain('PRJ-002');
    expect(pending).not.toContain('PRJ-003');
  });

  it('CT-04: o número de cada botão é igual ao de specs que o filtro mostra', () => {
    const counts = stateCounts(overview, projects);
    for (const state of WORK_STATES) expect(counts[state]).toBe(build({ state }).specs);
    expect(counts).toEqual({ andamento: 3, rascunhos: 3, arquivadas: 4, todas: 10 });

    const withoutPause = projects.map((project) => ({ ...project, paused_at: '', paused_reason: '' }));
    expect(stateCounts(overview, withoutPause).andamento).toBe(5);
    expect(stateCounts(overview, withoutPause).andamento).toBe(buildWork(withoutPause, overview, params()).specs);
  });

  it('CT-03: o projeto com 8 de 16 specs prontas escreve 8 de 16 specs e leva 8 e 16 ao anel', () => {
    const shop = rootOf(build(), 'PRJ-001');
    expect(shop?.done).toBe(8);
    expect(shop?.total).toBe(16);
    expect(shop && progressText(shop)).toBe('8 de 16 specs');
    expect(shop?.detail[0]).toBe('16 specs');
  });

  it('RF-02: a linha do projeto traz o selo de projectBadge, em andamento, pausado e o do status', () => {
    const all = build({ state: 'todas' });
    expect(rootOf(all, 'PRJ-001')?.statusLabel).toBe('em andamento');
    expect(rootOf(all, 'PRJ-004')?.statusLabel).toBe('pausado');
    expect(rootOf(all, 'PRJ-005')?.statusLabel).toBe('fechado');
    expect(rootOf(all, 'PRJ-004')?.status).toBe('project_paused');
  });
});
