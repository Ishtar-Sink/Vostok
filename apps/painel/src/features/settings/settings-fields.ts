import type { AllSettings, CatalogSetting } from '../../shared/api';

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

export interface SettingsAnchor {
  chave: string | null;
  grupo: string;
  anchor: string;
}

function decoded(hash: string): string {
  const text = hash.replace(/^#/, '');
  try {
    return decodeURIComponent(text);
  } catch {
    return text;
  }
}

/** Chave ou grupo apontado pelo endereço (`#autonomy.max_decisions` ou `#autonomy`); `null` sem correspondência. */
export function anchorOf(data: AllSettings, hash: string): SettingsAnchor | null {
  const text = decoded(hash);
  if (!text) return null;
  const groups = groupsOf(data);
  const key = data.chaves.find((item) => item.chave === text);
  if (key) {
    const group = groups.find((item) => item.name === key.grupo);
    return group ? { chave: key.chave, grupo: group.name, anchor: group.anchor } : null;
  }
  const group = groups.find((item) => item.anchor === text);
  return group ? { chave: null, grupo: group.name, anchor: group.anchor } : null;
}
