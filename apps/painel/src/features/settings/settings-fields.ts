import type { AllSettings, CatalogSetting } from '../../shared/api';

export interface SettingsGroupView {
  name: string;
  anchor: string;
  keys: CatalogSetting[];
}

/** As categorias da API, na ordem dela, com as chaves na ordem do catálogo; categoria sem chave fica fora. */
export function groupsOf(data: AllSettings): SettingsGroupView[] {
  return data.categorias.flatMap((categoria) => {
    const keys = data.chaves.filter((key) => key.categoria === categoria.nome);
    return keys.length > 0 ? [{ name: categoria.nome, anchor: categoria.ancora, keys }] : [];
  });
}

export interface SettingsAnchor {
  chave: string | null;
  categoria: string;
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

/**
 * Chave, categoria ou arquivo apontado pelo endereço (`#autonomy.max_decisions`, `#conducao` ou `#autonomy`); `null`
 * sem correspondência. O arquivo abre a categoria da primeira chave dele, que é a categoria padrão do arquivo.
 */
export function anchorOf(data: AllSettings, hash: string): SettingsAnchor | null {
  const text = decoded(hash);
  if (!text) return null;
  const groups = groupsOf(data);
  const key = data.chaves.find((item) => item.chave === text);
  if (key) {
    const group = groups.find((item) => item.name === key.categoria);
    return group ? { chave: key.chave, categoria: group.name, anchor: group.anchor } : null;
  }
  const group = groups.find((item) => item.anchor === text);
  if (group) return { chave: null, categoria: group.name, anchor: group.anchor };
  const inFile = data.chaves.find((item) => item.arquivo === `${text}.yml`);
  const ofFile = inFile ? groups.find((item) => item.name === inFile.categoria) : undefined;
  return ofFile ? { chave: null, categoria: ofFile.name, anchor: ofFile.anchor } : null;
}
