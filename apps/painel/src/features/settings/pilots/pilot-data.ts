import { useState } from 'react';
import type { AllSettings, CatalogSetting, CatalogValue } from '../../../shared/api';

export const PILOT_NAMES = { 1: 'Por grupo', 2: 'Página única com busca', 3: 'Tabela com filtros' } as const;

export interface SettingsGroupView {
  name: string;
  file: string;
  anchor: string;
  keys: CatalogSetting[];
}

/** Agrupa as chaves na ordem em que cada grupo aparece primeiro no catálogo. */
export function groupsOf(data: AllSettings): SettingsGroupView[] {
  const groups = new Map<string, SettingsGroupView>();
  for (const key of data.chaves) {
    const found = groups.get(key.grupo);
    if (found) found.keys.push(key);
    else groups.set(key.grupo, { name: key.grupo, file: key.arquivo, anchor: key.arquivo.replace(/\.yml$/, ''), keys: [key] });
  }
  return [...groups.values()];
}

function fold(text: string): string {
  return text.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();
}

export function matchesQuery(key: CatalogSetting, query: string): boolean {
  const needle = fold(query.trim());
  if (!needle) return true;
  return [key.rotulo, key.chave, key.ajuda, key.grupo].some((text) => fold(text).includes(needle));
}

export interface PilotFilter {
  group: string | null;
  structural: boolean;
  skill: boolean;
  query: string;
}

export function filterKeys(keys: CatalogSetting[], filter: PilotFilter): CatalogSetting[] {
  return keys.filter(
    (key) =>
      (filter.group === null || key.grupo === filter.group) &&
      (!filter.structural || key.estrutural) &&
      (!filter.skill || Boolean(key.skill)) &&
      matchesQuery(key, filter.query),
  );
}

/** Valores mudados só na tela: nunca saem do navegador. */
export function useLocalValues(): [Record<string, CatalogValue>, (chave: string, valor: CatalogValue) => void] {
  const [local, setLocal] = useState<Record<string, CatalogValue>>({});
  return [local, (chave, valor) => setLocal((current) => ({ ...current, [chave]: valor }))];
}

export function valueOf(key: CatalogSetting, local: Record<string, CatalogValue>): CatalogValue {
  return key.chave in local ? local[key.chave] : key.valor;
}
