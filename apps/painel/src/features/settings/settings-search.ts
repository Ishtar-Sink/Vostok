import type { AllSettings } from '../../shared/api';
import { groupsOf, type SettingsGroupView } from './settings-fields';

export interface SearchResult {
  terms: string[];
  total: number;
  groups: SettingsGroupView[];
  counts: Record<string, number>;
}

export interface MarkedPart {
  text: string;
  marked: boolean;
}

export function fold(text: string): string {
  return [...text].map((char) => char.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()).join('');
}

export function searchTerms(query: string): string[] {
  return fold(query.trim()).split(/\s+/).filter(Boolean);
}

export function searchSettings(data: AllSettings, query: string): SearchResult {
  const terms = searchTerms(query);
  if (terms.length === 0) {
    return { terms, total: 0, groups: [], counts: Object.fromEntries(data.categorias.map((categoria) => [categoria.nome, 0])) };
  }
  const hits = data.chaves.filter((key) => {
    const haystack = fold([key.rotulo, key.chave, key.ajuda, key.categoria, key.subgrupo ?? ''].join(' '));
    return terms.every((term) => haystack.includes(term));
  });
  const groups = groupsOf({ ...data, chaves: hits }).sort((a, b) => Number(b.essential.length > 0) - Number(a.essential.length > 0));
  const counts = Object.fromEntries(data.categorias.map((categoria) => [categoria.nome, hits.filter((key) => key.categoria === categoria.nome).length]));
  return { terms, total: hits.length, groups, counts };
}

/** Os trechos do texto original onde algum termo aparece, ignorando acento e caixa. */
export function markRanges(text: string, terms: string[]): MarkedPart[] {
  if (text === '') return [];
  if (terms.length === 0) return [{ text, marked: false }];
  const chars = [...text];
  const origin: number[] = [];
  let folded = '';
  chars.forEach((char, index) => {
    const piece = fold(char);
    folded += piece;
    for (let i = 0; i < piece.length; i += 1) origin.push(index);
  });
  const marked = new Array<boolean>(chars.length).fill(false);
  for (const term of terms) {
    for (let at = folded.indexOf(term); at >= 0; at = folded.indexOf(term, at + 1)) {
      for (let i = at; i < at + term.length; i += 1) marked[origin[i] as number] = true;
    }
  }
  const parts: MarkedPart[] = [];
  chars.forEach((char, index) => {
    const last = parts[parts.length - 1];
    if (last && last.marked === marked[index]) last.text += char;
    else parts.push({ text: char, marked: marked[index] as boolean });
  });
  return parts;
}
