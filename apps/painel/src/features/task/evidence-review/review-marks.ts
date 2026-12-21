import type { ReviewValue } from '../../../ui';

export type MarkValue = ReviewValue;

/** Marcas por número de item (de 1 em diante) do "Deve acontecer". */
export type Marks = Readonly<Record<number, MarkValue>>;

export interface MarksState {
  complete: boolean;
  failed: number[];
  missing: number[];
}

const SEPARATOR = ', ';

export function marksState(total: number, marks: Marks): MarksState {
  const failed: number[] = [];
  const missing: number[] = [];
  for (let item = 1; item <= total; item += 1) {
    const mark = marks[item];
    if (mark === undefined) missing.push(item);
    else if (mark === 'fail') failed.push(item);
  }
  return { complete: failed.length === 0 && missing.length === 0, failed, missing };
}

/** Corpo do POST: `fail` vira `falhou`; sem marcas não há corpo. */
export function marksBody(marks: Marks): Record<string, 'ok' | 'falhou' | 'na'> | undefined {
  const entries = Object.entries(marks);
  if (entries.length === 0) return undefined;
  return Object.fromEntries(entries.map(([item, mark]) => [item, mark === 'fail' ? 'falhou' : mark]));
}

function numbers(items: number[]): string {
  return items.join(SEPARATOR);
}

function failedSentence(failed: number[], tail: string, tailPlural: string): string {
  return failed.length === 1 ? `Item ${failed[0]} falhou: ${tail}` : `Itens ${numbers(failed)} falharam: ${tailPlural}`;
}

/** Por que o aceite está desligado; vazio quando está ligado. A falha vence a falta de marca. */
export function acceptHint({ failed, missing }: MarksState): string {
  if (failed.length > 0) return failedSentence(failed, 'só a recusa segue.', 'só a recusa segue.');
  if (missing.length === 0) return '';
  return missing.length === 1 ? `Marque o item ${missing[0]} para aceitar.` : `Marque os itens ${numbers(missing)} para aceitar.`;
}

/** Aviso da caixa de recusa: o painel grava o número dos itens que falharam no começo do motivo. */
export function rejectHint({ failed }: MarksState): string {
  if (failed.length === 0) return '';
  return failedSentence(failed, 'o painel grava o número no começo do motivo.', 'o painel grava os números no começo do motivo.');
}
