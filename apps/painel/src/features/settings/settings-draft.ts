import type { AllSettings, CatalogSetting, CatalogValue } from '../../shared/api';

/** Valores mudados na tela, por chave do catálogo, ainda não gravados. */
export type Draft = Record<string, CatalogValue>;

export function shownValue(key: CatalogSetting, draft: Draft): CatalogValue {
  return key.chave in draft ? draft[key.chave] : key.valor;
}

function sameValue(left: CatalogValue, right: CatalogValue): boolean {
  if (Array.isArray(left) || Array.isArray(right)) {
    return Array.isArray(left) && Array.isArray(right) && left.length === right.length && left.every((item, index) => item === right[index]);
  }
  return left === right;
}

function changedKeys(data: AllSettings, draft: Draft): CatalogSetting[] {
  return data.chaves.filter((key) => key.chave in draft && !sameValue(draft[key.chave], key.valor));
}

export function changedValues(data: AllSettings, draft: Draft): Record<string, CatalogValue> {
  return Object.fromEntries(changedKeys(data, draft).map((key) => [key.chave, draft[key.chave]]));
}

export function structuralChanges(data: AllSettings, draft: Draft): CatalogSetting[] {
  return changedKeys(data, draft).filter((key) => key.estrutural);
}

/** O sha256 lido só dos arquivos das chaves citadas, para a CLI recusar o arquivo que mudou depois. */
export function filesFor(data: AllSettings, chaves: string[]): Record<string, string> {
  const files = new Set(data.chaves.filter((key) => chaves.includes(key.chave)).map((key) => key.arquivo));
  return Object.fromEntries([...files].filter((file) => file in data.arquivos).map((file) => [file, data.arquivos[file]]));
}

export function localErrors(data: AllSettings, draft: Draft): Record<string, string> {
  return Object.fromEntries(
    changedKeys(data, draft)
      .filter((key) => key.tipo === 'numero' && !Number.isInteger(draft[key.chave]))
      .map((key) => [key.chave, 'Informe um número inteiro.']),
  );
}
