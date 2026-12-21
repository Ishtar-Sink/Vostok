import { useCallback, useEffect, useState } from 'react';
import { sessionToken } from '../../shared/session-token';
import type { QuestionsDocument } from './questions-types';

export type AnswerChoice = { opcao: string } | { recomendada: true } | { outro: string };

export type AnswerResult = { ok: true; document: QuestionsDocument } | { ok: false; status: number; message: string };

const BAD_REQUEST = 400;
const NOT_FOUND = 404;

const ANSWER_ERRORS: Record<number, string> = {
  403: 'O painel recusou a gravação: recarregue a página.',
  404: 'Pergunta ou escopo não encontrado.',
  409: 'As perguntas mudaram depois de abertas, talvez por uma resposta no chat. Recarreguei a lista e mantive o seu texto: escolha de novo.',
  500: 'O painel não conseguiu gravar: tente de novo.',
};
const INVALID_ANSWER = 'Resposta inválida.';
const NO_CONNECTION = 'Sem conexão com o painel.';

const answerUrl = (scope: string, id: string) =>
  `/api/perguntas/${encodeURIComponent(scope)}/${id.split('/').map(encodeURIComponent).join('/')}/responder`;

async function failureOf(response: Response): Promise<AnswerResult> {
  if (response.status === BAD_REQUEST) {
    const served = (await response.text()).trim();
    return { ok: false, status: response.status, message: served || INVALID_ANSWER };
  }
  return { ok: false, status: response.status, message: ANSWER_ERRORS[response.status] ?? `Erro ${response.status}.` };
}

export async function answerQuestion(scope: string, id: string, choice: AnswerChoice, comentario: string, sha256: string): Promise<AnswerResult> {
  try {
    const response = await fetch(answerUrl(scope, id), {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-Vostok-Token': sessionToken() },
      body: JSON.stringify({ ...choice, comentario, sha256 }),
    });
    if (!response.ok) return await failureOf(response);
    return { ok: true, document: (await response.json()) as QuestionsDocument };
  } catch {
    return { ok: false, status: 0, message: NO_CONNECTION };
  }
}

type Loaded = { state: 'loading' } | { state: 'notfound' } | { state: 'error'; message: string } | { state: 'ready'; document: QuestionsDocument };

export interface QuestionsResource {
  state: Loaded['state'];
  document?: QuestionsDocument;
  message?: string;
  replace: (document: QuestionsDocument) => void;
  reload: () => Promise<void>;
}

async function readDocument(scope: string): Promise<Loaded> {
  try {
    const response = await fetch(`/api/perguntas/${scope}`);
    if (response.status === NOT_FOUND) return { state: 'notfound' };
    if (!response.ok) return { state: 'error', message: `Erro ${response.status}.` };
    return { state: 'ready', document: (await response.json()) as QuestionsDocument };
  } catch {
    return { state: 'error', message: NO_CONNECTION };
  }
}

/** Lê as perguntas do escopo e lê de novo a cada `version`, mantendo o documento anterior até a nova leitura chegar. */
export function useQuestions(scope: string, version: number): QuestionsResource {
  const [loaded, setLoaded] = useState<Loaded>({ state: 'loading' });
  const reload = useCallback(async () => setLoaded(await readDocument(scope)), [scope]);
  const replace = useCallback((document: QuestionsDocument) => setLoaded({ state: 'ready', document }), []);

  useEffect(() => {
    let active = true;
    readDocument(scope).then((next) => active && setLoaded(next));
    return () => {
      active = false;
    };
  }, [scope, version]);

  return {
    state: loaded.state,
    document: loaded.state === 'ready' ? loaded.document : undefined,
    message: loaded.state === 'error' ? loaded.message : undefined,
    replace,
    reload,
  };
}
