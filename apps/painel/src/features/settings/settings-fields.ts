import type { AllSettings, CatalogSetting } from '../../shared/api';

export interface SettingsGroupView {
  name: string;
  file: string;
  anchor: string;
  keys: CatalogSetting[];
}

/** Os grupos da API, na ordem dela, com as chaves na ordem do catálogo; grupo sem chave fica fora. */
export function groupsOf(data: AllSettings): SettingsGroupView[] {
  return (data.grupos ?? []).flatMap((grupo) => {
    const keys = data.chaves.filter((key) => key.grupo === grupo.nome);
    return keys.length > 0 ? [{ name: grupo.nome, file: keys[0].arquivo, anchor: grupo.ancora, keys }] : [];
  });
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
