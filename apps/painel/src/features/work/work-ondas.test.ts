import { describe, expect, it } from 'vitest';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { overview, projects } from './work-ondas-fixture';
import { buildWork, progressText, type WorkRow } from './work-rows';

const ids = (rows: { id: string }[]) => rows.map((row) => row.id);
const keys = (rows: { key: string }[]) => rows.map((row) => row.key);
const build = (over: Partial<WorkParams> = {}) => buildWork(projects, overview, { ...DEFAULT_WORK_PARAMS, ...over });
const waveOf = (work: ReturnType<typeof build>, key: string) => work.childrenOf('PRJ-001').find((row) => row.key === key);

describe('ondas do projeto na Árvore', () => {
  it('CT-05: as ondas saem em ordem numérica e as sem onda por último em Sem onda', () => {
    const rows = build({ state: 'todas' }).childrenOf('PRJ-001');
    expect(keys(rows)).toEqual(['PRJ-001/onda-1', 'PRJ-001/onda-2', 'PRJ-001/onda-3', 'PRJ-001/onda-10', 'PRJ-001/sem-onda']);
    expect(rows.map((row) => row.title)).toEqual(['Onda 1', 'Onda 2', 'Onda 3', 'Onda 10', 'Sem onda']);
    expect(rows.map((row) => row.level)).toEqual(['wave', 'wave', 'wave', 'wave', 'wave']);
  });

  it('CB-09: a spec sem project_wave, aberta ou arquivada, fica em Sem onda depois das ondas numeradas', () => {
    expect(ids(build({ state: 'todas' }).childrenOf('PRJ-001/sem-onda')).sort()).toEqual(['SPEC-012', 'SPEC-013']);
    expect(ids(build().childrenOf('PRJ-001/sem-onda'))).toEqual(['SPEC-012']);
  });

  it('CT-06: a onda mostra o progresso da onda inteira, sem a cancelada, com só as specs do filtro dentro', () => {
    const work = build();
    const wave = waveOf(work, 'PRJ-001/onda-2');
    expect(wave?.done).toBe(2);
    expect(wave?.total).toBe(5);
    expect(progressText(wave as WorkRow)).toBe('2 de 5 specs');
    const inside = ids(work.childrenOf('PRJ-001/onda-2'));
    expect(inside).toEqual(['SPEC-007', 'SPEC-008', 'SPEC-009']);
    for (const id of ['SPEC-004', 'SPEC-005', 'SPEC-006']) expect(inside).not.toContain(id);
  });

  it('RF-09: o progresso da onda ignora o filtro e a busca e não mistura ondas de outros projetos', () => {
    const work = build();
    const first = waveOf(work, 'PRJ-001/onda-1');
    expect([first?.done, first?.total, progressText(first as WorkRow)]).toEqual([3, 3, '3 de 3 specs']);
    expect(ids(work.childrenOf('PRJ-001/onda-1'))).toEqual(['SPEC-003']);
    expect(progressText(waveOf(work, 'PRJ-001/onda-3') as WorkRow)).toBe('0 de 2 specs');
    const loose = waveOf(work, 'PRJ-001/sem-onda') as WorkRow;
    expect(progressText(loose)).toBe('1 de 2 specs');
    expect(ids(work.childrenOf('PRJ-001/sem-onda'))).toEqual(['SPEC-012']);
    const searched = build({ search: 'SPEC-010' });
    expect(progressText(waveOf(searched, 'PRJ-001/onda-3') as WorkRow)).toBe('0 de 2 specs');
    const other = work.childrenOf('PRJ-003')[0];
    expect([other.done, other.total, progressText(other)]).toEqual([0, 1, '0 de 1 spec']);
  });

  it('CB-10: a onda sem nenhuma spec que passe no filtro não aparece', () => {
    expect(keys(build().childrenOf('PRJ-001'))).toEqual(['PRJ-001/onda-1', 'PRJ-001/onda-2', 'PRJ-001/onda-3', 'PRJ-001/sem-onda']);
    expect(keys(build({ state: 'todas' }).childrenOf('PRJ-001'))).toContain('PRJ-001/onda-10');
    expect(keys(build({ search: 'SPEC-010' }).childrenOf('PRJ-001'))).toEqual(['PRJ-001/onda-3']);
  });

  it('RF-08: a linha de onda desce um nível, as specs e tarefas dela descem outro e a linha não tem selo, pendência nem destino', () => {
    const work = build();
    const wave = waveOf(work, 'PRJ-001/onda-3') as WorkRow;
    expect(wave).toMatchObject({ depth: 1, hasChildren: true, status: '', statusLabel: '', pendency: '', href: '', parent: 'PRJ-001' });
    expect(work.childrenOf('PRJ-001/onda-3')[0].depth).toBe(2);
    expect(work.childrenOf('SPEC-010')[0].depth).toBe(3);
    expect(work.roots.find((row) => row.id === 'PRJ-001')?.hasChildren).toBe(true);
  });

  it('FA-03: o projeto sem nenhuma spec com onda mostra as specs direto, sem linhas de onda', () => {
    const work = build();
    const rows = work.childrenOf('PRJ-002');
    expect(ids(rows)).toEqual(['SPEC-015', 'SPEC-016']);
    expect(rows.map((row) => [row.level, row.depth])).toEqual([['spec', 1], ['spec', 1]]);
    expect(work.childrenOf('SPEC-016')[0].depth).toBe(2);
  });

  it('RF-08: o texto de progresso da onda escreve N de M specs, no singular com uma só e sem specs quando a conta é zero', () => {
    const wave = waveOf(build(), 'PRJ-001/onda-3') as WorkRow;
    expect(progressText({ ...wave, done: 0, total: 1 })).toBe('0 de 1 spec');
    expect(progressText({ ...wave, done: 0, total: 0 })).toBe('sem specs');
  });
});
