import type { AllSettings, CatalogSetting } from '../../shared/api';

const NO_SUBGROUP = 'Outros';

export interface AdvancedSubgroup {
  subgroup: string;
  keys: CatalogSetting[];
}

export interface SettingsGroupView {
  name: string;
  anchor: string;
  summary: string;
  keys: CatalogSetting[];
  essential: CatalogSetting[];
  advanced: AdvancedSubgroup[];
  advancedCount: number;
}

function subgroupsOf(keys: CatalogSetting[]): AdvancedSubgroup[] {
  const found: AdvancedSubgroup[] = [];
  for (const key of keys) {
    const subgroup = key.subgrupo ?? NO_SUBGROUP;
    const existing = found.find((item) => item.subgroup === subgroup);
    if (existing) existing.keys.push(key);
    else found.push({ subgroup, keys: [key] });
  }
  return found;
}

/** As categorias da API, na ordem dela, com as chaves na ordem do catálogo; categoria sem chave fica fora. */
export function groupsOf(data: AllSettings): SettingsGroupView[] {
  return data.categorias.flatMap((categoria) => {
    const keys = data.chaves.filter((key) => key.categoria === categoria.nome);
    if (keys.length === 0) return [];
    const advancedKeys = keys.filter((key) => key.nivel === 'avancado');
    return [{
      name: categoria.nome,
      anchor: categoria.ancora,
      summary: categoria.resumo,
      keys,
      essential: keys.filter((key) => key.nivel !== 'avancado'),
      advanced: subgroupsOf(advancedKeys),
      advancedCount: advancedKeys.length,
    }];
  });
}

export interface SettingsAnchor {
  chave: string | null;
  categoria: string;
  anchor: string;
  /** O endereço é de uma chave avançada: a categoria abre com o Avançado aberto. */
  advanced: boolean;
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
    return group ? { chave: key.chave, categoria: group.name, anchor: group.anchor, advanced: key.nivel === 'avancado' } : null;
  }
  const group = groups.find((item) => item.anchor === text);
  if (group) return { chave: null, categoria: group.name, anchor: group.anchor, advanced: false };
  const inFile = data.chaves.find((item) => item.arquivo === `${text}.yml`);
  const ofFile = inFile ? groups.find((item) => item.name === inFile.categoria) : undefined;
  return ofFile ? { chave: null, categoria: ofFile.name, anchor: ofFile.anchor, advanced: false } : null;
}
