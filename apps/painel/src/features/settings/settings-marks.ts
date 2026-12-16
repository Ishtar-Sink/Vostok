import type { AllSettings } from '../../shared/api';

export interface CategoryMark {
  changed: boolean;
  error: boolean;
}

function categoriesOf(data: AllSettings, keys: string[]): Set<string> {
  return new Set(data.chaves.filter((key) => keys.includes(key.chave)).map((key) => key.categoria));
}

/** O ponto de cada categoria da API: com mudança não salva e com erro, mesmo se a chave está no Avançado. */
export function categoryMarks(data: AllSettings, changed: string[], withError: string[]): Record<string, CategoryMark> {
  const changedCategories = categoriesOf(data, changed);
  const errorCategories = categoriesOf(data, withError);
  return Object.fromEntries(
    data.categorias.map((categoria) => [categoria.nome, { changed: changedCategories.has(categoria.nome), error: errorCategories.has(categoria.nome) }]),
  );
}
