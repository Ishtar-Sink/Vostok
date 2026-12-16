import type { AllSettings } from '../../shared/api';
import { changedValues, structuralChanges, type Draft } from './settings-draft';

export interface ChangeSummary {
  count: number;
  categories: string[];
  structural: number;
}

/** O que a barra de salvar conta: as mudanças, as categorias delas na ordem da API e as estruturais. */
export function changeSummary(data: AllSettings, draft: Draft): ChangeSummary {
  const changed = Object.keys(changedValues(data, draft));
  const inChanged = new Set(data.chaves.filter((key) => changed.includes(key.chave)).map((key) => key.categoria));
  return {
    count: changed.length,
    categories: data.categorias.map((categoria) => categoria.nome).filter((nome) => inChanged.has(nome)),
    structural: structuralChanges(data, draft).length,
  };
}
