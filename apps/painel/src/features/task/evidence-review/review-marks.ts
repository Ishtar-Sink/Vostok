import type { ReviewValue } from '../../../ui';
import type { EvidenceNotes } from '../evidence-list/evidence-items';

export type MarkValue = ReviewValue;

/** Marcas por código do item: `1` no "Deve acontecer", `A1` no "Antes" e `B1` nos casos de borda. */
export type Marks = Readonly<Record<string, MarkValue>>;

export type ServedMark = 'ok' | 'falhou' | 'na' | 'bloqueado';

export interface MarksState {
  complete: boolean;
  failed: string[];
  blocked: string[];
  missing: string[];
}

export const BEFORE_PREFIX = 'A';
export const EDGE_PREFIX = 'B';

const SEPARATOR = ', ';
const SERVED: Record<MarkValue, ServedMark> = { ok: 'ok', fail: 'falhou', na: 'na', blocked: 'bloqueado' };

export function itemCodes(items: readonly string[] = [], prefix = ''): string[] {
  return items.map((_, index) => `${prefix}${index + 1}`);
}

/** Itens que o aceite exige: os do Deve e, no teste manual, os casos de borda. */
export function requiredItems({ must, edgeItems }: EvidenceNotes, manual: boolean): string[] {
  return [...itemCodes(must), ...(manual ? itemCodes(edgeItems, EDGE_PREFIX) : [])];
}

/** A falha no Antes não reprova; o bloqueio impede o aceite em qualquer item. */
export function marksState(required: readonly string[], marks: Marks): MarksState {
  const others = Object.keys(marks).filter((item) => !required.includes(item));
  const failed = required.filter((item) => marks[item] === 'fail');
  const blocked = [...others, ...required].filter((item) => marks[item] === 'blocked');
  const missing = required.filter((item) => marks[item] === undefined);
  return { complete: failed.length + blocked.length + missing.length === 0, failed, blocked, missing };
}

/** Marcas no formato do servidor; sem marcas não há corpo. */
export function marksBody(marks: Marks): Record<string, ServedMark> | undefined {
  const entries = Object.entries(marks);
  if (entries.length === 0) return undefined;
  return Object.fromEntries(entries.map(([item, mark]) => [item, SERVED[mark]]));
}

export function sameMarks(one: Marks, other: Marks): boolean {
  const items = Object.keys(one);
  return items.length === Object.keys(other).length && items.every((item) => one[item] === other[item]);
}

/** Marcas do servidor no formato da tela. */
export function marksFrom(served: Record<string, string>): Marks {
  const values = Object.keys(SERVED) as MarkValue[];
  return Object.fromEntries(
    Object.entries(served).flatMap(([item, mark]) => {
      const value = values.find((candidate) => SERVED[candidate] === mark);
      return value ? [[item, value]] : [];
    }),
  );
}

function failedSentence(failed: string[], tail: string, tailPlural: string): string {
  return failed.length === 1 ? `Item ${failed[0]} falhou: ${tail}` : `Itens ${failed.join(SEPARATOR)} falharam: ${tailPlural}`;
}

/** Por que o aceite está desligado; vazio quando está ligado. A falha vence o bloqueio, que vence a falta de marca. */
export function acceptHint({ failed, blocked, missing }: MarksState): string {
  if (failed.length > 0) return failedSentence(failed, 'só a recusa segue.', 'só a recusa segue.');
  if (blocked.length > 0) {
    const items = blocked.join(SEPARATOR);
    return blocked.length === 1 ? `Item ${items} bloqueado: o aceite não segue.` : `Itens ${items} bloqueados: o aceite não segue.`;
  }
  if (missing.length === 0) return '';
  return missing.length === 1 ? `Marque o item ${missing[0]} para aceitar.` : `Marque os itens ${missing.join(SEPARATOR)} para aceitar.`;
}

/** Aviso da caixa de recusa: o painel grava o número dos itens que falharam no começo do motivo. */
export function rejectHint({ failed }: MarksState): string {
  if (failed.length === 0) return '';
  return failedSentence(failed, 'o painel grava o número no começo do motivo.', 'o painel grava os números no começo do motivo.');
}
