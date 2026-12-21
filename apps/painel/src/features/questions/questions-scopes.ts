import { useResource } from '../../shared/api';

export interface QuestionScope {
  escopo: string;
  titulo: string;
  abertas: number;
}

const SCOPES_URL = '/api/perguntas';

/** Os escopos com perguntas em aberto; vazio enquanto carrega, se a leitura falha ou sem a lista. */
export function useQuestionScopes(version: number): QuestionScope[] {
  const resource = useResource<{ escopos?: QuestionScope[] }>(SCOPES_URL, version);
  return resource.kind === 'ready' ? (resource.data.escopos ?? []) : [];
}

export const openLabel = (count: number) => `${String(count)} ${count === 1 ? 'pergunta' : 'perguntas'}`;
