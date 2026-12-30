import { sessionToken } from './session-token';

export type ReviewAction = 'aceitar' | 'recusar' | 'bloquear' | 'retirar';

export type ReviewResult = { ok: true } | { ok: false; status: number; message: string; served?: string };

type ReviewMarksBody = Record<string, 'ok' | 'falhou' | 'na' | 'bloqueado'>;

const BAD_REQUEST = 400;
const CONFLICT = 409;

const REVIEW_ERRORS: Record<number, string> = {
  400: 'Escreva o motivo.',
  403: 'O painel recusou a gravação: recarregue a página.',
  404: 'Evidência não encontrada.',
  409: 'A evidência mudou ou a tarefa não está em conferência: recarregue a página.',
};

function bodyOf(texto: string, sha256: string, marks?: ReviewMarksBody) {
  const base = sha256 ? { texto, sha256 } : { texto };
  return marks && Object.keys(marks).length > 0 ? { ...base, marcas: marks } : base;
}

async function failureOf(response: Response, withMarks: boolean): Promise<ReviewResult> {
  const known = REVIEW_ERRORS[response.status] ?? `Erro ${response.status}.`;
  if (response.status === CONFLICT) {
    const served = (await response.text()).trim();
    const failure = { ok: false as const, status: response.status, message: known };
    return served ? { ...failure, served } : failure;
  }
  if (!withMarks || response.status !== BAD_REQUEST) return { ok: false, status: response.status, message: known };
  const served = (await response.text()).trim();
  return { ok: false, status: response.status, message: served || known };
}

async function postReview(
  action: ReviewAction,
  spec: string,
  task: string,
  id: string,
  sha256: string,
  texto: string,
  marks?: ReviewMarksBody,
): Promise<ReviewResult> {
  const url = `/api/tarefas/${encodeURIComponent(spec)}/${encodeURIComponent(task)}/evidencias/${encodeURIComponent(id)}/${action}`;
  const body = bodyOf(texto, sha256, marks);
  try {
    const response = await fetch(url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-Vostok-Token': sessionToken() },
      body: JSON.stringify(body),
    });
    if (response.ok) return { ok: true };
    return await failureOf(response, 'marcas' in body);
  } catch {
    return { ok: false, status: 0, message: 'Sem conexão com o painel.' };
  }
}

export const acceptEvidence = (spec: string, task: string, id: string, sha256: string, texto = '', marks?: ReviewMarksBody) =>
  postReview('aceitar', spec, task, id, sha256, texto, marks);

export const rejectEvidence = (spec: string, task: string, id: string, sha256: string, texto: string, marks?: ReviewMarksBody) =>
  postReview('recusar', spec, task, id, sha256, texto, marks);

export const blockEvidence = (spec: string, task: string, id: string, sha256: string, texto: string, marks?: ReviewMarksBody) =>
  postReview('bloquear', spec, task, id, sha256, texto, marks);

export const withdrawReview = (spec: string, task: string, id: string, sha256: string, texto: string) =>
  postReview('retirar', spec, task, id, sha256, texto);
