import { sessionToken } from '../../../shared/session-token';

export type Stage = 'antes' | 'depois';

export interface CaseRef {
  spec: string;
  task: string;
  id: string;
}

export interface ManualAttachment {
  etapa: Stage;
  arquivo: string;
  origem: 'usuario' | 'agente';
  /** Arquivo do lugar usado antes do roteiro. */
  antigo: boolean;
  /** O arquivo ainda existe na pasta do teste. */
  presente: boolean;
  /** Caminho a partir da raiz do projeto. */
  caminho: string;
}

export interface ManualProgress {
  id: string;
  arquivo: string;
  sha256: string;
  marcas: Record<string, string>;
  notas: Record<string, string>;
  motivo_sem_antes: string;
  anexos: ManualAttachment[];
  avisos: string[];
}

/** O andamento inteiro enviado ao servidor, que troca o anterior por ele. */
export interface SavedAnswers {
  marcas: Record<string, string>;
  notas: Record<string, string>;
}

export type ManualResult = { ok: true; progress: ManualProgress } | { ok: false; status: number; message: string };

const NO_CONNECTION = 'Sem conexão com o painel.';

function caseUrl({ spec, task, id }: CaseRef): string {
  return `/api/tarefas/${encodeURIComponent(spec)}/${encodeURIComponent(task)}/evidencias/${encodeURIComponent(id)}`;
}

async function request(url: string, init?: RequestInit): Promise<ManualResult> {
  try {
    const response = await fetch(url, init);
    if (response.ok) return { ok: true, progress: (await response.json()) as ManualProgress };
    const served = (await response.text()).trim();
    return { ok: false, status: response.status, message: served || `Erro ${response.status}.` };
  } catch {
    return { ok: false, status: 0, message: NO_CONNECTION };
  }
}

function post(url: string, body: BodyInit, contentType: string): Promise<ManualResult> {
  return request(url, { method: 'POST', headers: { 'Content-Type': contentType, 'X-Vostok-Token': sessionToken() }, body });
}

export function readProgress(ref: CaseRef): Promise<ManualResult> {
  return request(`${caseUrl(ref)}/andamento`);
}

export function saveAnswers(ref: CaseRef, answers: SavedAnswers): Promise<ManualResult> {
  return post(`${caseUrl(ref)}/andamento`, JSON.stringify(answers), 'application/json');
}

export function sendAttachment(ref: CaseRef, file: File, stage: Stage): Promise<ManualResult> {
  return post(`${caseUrl(ref)}/anexos?nome=${encodeURIComponent(file.name)}&etapa=${stage}`, file, 'application/octet-stream');
}

export function removeAttachment(ref: CaseRef, { etapa, arquivo }: ManualAttachment): Promise<ManualResult> {
  return post(`${caseUrl(ref)}/anexos/remover`, JSON.stringify({ etapa, arquivo }), 'application/json');
}
