import { useResource, type Resource } from './api';

export type ConferenceEvidenceType = 'log' | 'diff' | 'print' | 'video';

export interface ConferenceEvidence {
  id: string;
  title: string;
  type: ConferenceEvidenceType;
  /** Notas da evidência (Trecho, Falha e afins); as chaves vêm da leitura da fila (TASK-22). */
  notes: Record<string, string>;
  /** Itens do `Deve:` na ordem; ausente ou vazia sem `Deve:`, conferida como antes (SPEC-105, RF-42). */
  must?: string[];
  hash: string;
}

export interface ConferenceTask {
  spec: string;
  spec_title: string;
  task: string;
  task_title: string;
  evidences: ConferenceEvidence[];
}

/** A fila de todas as evidências a conferir das specs abertas, na ordem das linhas do Início. */
export interface ConferenceQueue {
  total: number;
  tasks: ConferenceTask[];
}

export const CONFERENCE_URL = '/api/conferencia';

export function useConferenceQueue(version: number): Resource<ConferenceQueue> {
  return useResource<ConferenceQueue>(CONFERENCE_URL, version);
}
