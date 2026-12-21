import type { SpecMeta } from '../../shared/api';
import { isSpecDone } from '../projects/project-status';

export interface WaveGroup<T> {
  /** `onda-2` ou `sem-onda`: a chave da linha, depois do ID do projeto. */
  slug: string;
  title: string;
  /** As specs escolhidas pelo filtro que pertencem à onda. */
  items: T[];
  /** Progresso da onda inteira, com as specs que o filtro deixou de fora e sem as canceladas (RF-09, RN-02). */
  done: number;
  total: number;
}

/** Número da onda da spec, do `project_wave`; ausente, vazio ou não numérico é sem onda. */
export function waveNumber(meta: SpecMeta): number | null {
  const value = (meta.project_wave ?? '').trim();
  return /^\d+$/.test(value) ? Number(value) : null;
}

/** A onda começa fechada só quando todas as specs da conta estão prontas; sem spec na conta, começa aberta (RF-10). */
export const isWaveDone = (done: number, total: number): boolean => total > 0 && done === total;

/**
 * Agrupa por onda as specs escolhidas de um projeto: ondas em ordem crescente e "Sem onda" por último.
 * `all` traz todas as specs do projeto, abertas e arquivadas, e dá o progresso de cada onda.
 * Sem nenhuma spec com onda em `all`, devolve `[]` e o projeto fica sem nível de onda (FA-03);
 * onda sem spec escolhida não vira grupo (CB-10).
 */
export function groupByWave<T extends { meta: SpecMeta }>(selected: T[], all: SpecMeta[]): WaveGroup<T>[] {
  if (!all.some((meta) => waveNumber(meta) !== null)) return [];
  const numbers = [...new Set(selected.map((item) => waveNumber(item.meta)))].sort((a, b) => (a ?? Infinity) - (b ?? Infinity));
  return numbers.map((number) => {
    const counted = all.filter((meta) => waveNumber(meta) === number && meta.status !== 'cancelled');
    return {
      slug: number === null ? 'sem-onda' : `onda-${String(number)}`,
      title: number === null ? 'Sem onda' : `Onda ${String(number)}`,
      items: selected.filter((item) => waveNumber(item.meta) === number),
      done: counted.filter((meta) => isSpecDone(meta.status)).length,
      total: counted.length,
    };
  });
}
