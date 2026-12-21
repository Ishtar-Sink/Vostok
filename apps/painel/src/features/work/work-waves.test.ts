import { describe, expect, it } from 'vitest';
import type { SpecMeta } from '../../shared/api';
import { meta } from './work-fixture';
import { groupByWave, isWaveDone, waveNumber } from './work-waves';

const spec = (id: string, status: string, wave?: string) => ({ meta: meta(id, { status, ...(wave === undefined ? {} : { project_wave: wave }) }) as SpecMeta });

describe('ondas do projeto', () => {
  it('RF-08: waveNumber lê só números inteiros do project_wave', () => {
    expect(waveNumber(spec('SPEC-001', 'draft', '2').meta)).toBe(2);
    expect(waveNumber(spec('SPEC-001', 'draft', '10').meta)).toBe(10);
    expect(waveNumber(spec('SPEC-001', 'draft', '').meta)).toBeNull();
    expect(waveNumber(spec('SPEC-001', 'draft', 'x').meta)).toBeNull();
    expect(waveNumber(spec('SPEC-001', 'draft').meta)).toBeNull();
  });

  it('RF-10: isWaveDone é verdadeiro só quando todas as specs da conta estão prontas', () => {
    expect(isWaveDone(3, 3)).toBe(true);
    expect(isWaveDone(2, 5)).toBe(false);
    expect(isWaveDone(0, 0)).toBe(false);
  });

  it('RF-08: groupByWave ordena as ondas pelo número, deixa Sem onda por último e devolve vazio sem nenhuma onda', () => {
    const all = [spec('SPEC-001', 'draft', '10'), spec('SPEC-002', 'draft', '2'), spec('SPEC-003', 'draft'), spec('SPEC-004', 'draft', '')];
    const groups = groupByWave(all, all.map((item) => item.meta));
    expect(groups.map((group) => group.title)).toEqual(['Onda 2', 'Onda 10', 'Sem onda']);
    expect(groups.map((group) => group.slug)).toEqual(['onda-2', 'onda-10', 'sem-onda']);
    expect(groups[2].items.map((item) => item.meta.id)).toEqual(['SPEC-003', 'SPEC-004']);
    expect(groupByWave(all.slice(2), all.slice(2).map((item) => item.meta))).toEqual([]);
  });

  it('RF-09: groupByWave soma o progresso de todas as specs do projeto, sem as canceladas, e não só o das escolhidas', () => {
    const all = [spec('SPEC-001', 'archived', '2'), spec('SPEC-002', 'implemented', '2'), spec('SPEC-003', 'cancelled', '2'), spec('SPEC-004', 'draft', '2'), spec('SPEC-005', 'draft', '2'), spec('SPEC-006', 'draft', '3'), spec('SPEC-007', 'draft', '2')];
    const groups = groupByWave([all[3], all[4]], all.map((item) => item.meta));
    expect(groups).toHaveLength(1);
    expect(groups[0].title).toBe('Onda 2');
    expect(groups[0].items).toHaveLength(2);
    expect(groups[0].done).toBe(2);
    expect(groups[0].total).toBe(5);
  });
});
