import { useResource, type Resource } from './api';

export type ConferenceEvidenceType = 'log' | 'diff' | 'print' | 'video';

export interface MachineItem {
  campo: string;
  texto: string;
  passou: boolean;
  linha: number | null;
}

/** O que a máquina comparou; nulo quando a evidência mudou depois ou o registro falta. */
export interface MachineVerdict {
  resultado: 'passou' | 'reprovou' | 'humano';
  oraculo: string;
  itens: MachineItem[];
}

export interface ConferenceEvidence {
  id: string;
  title: string;
  type: ConferenceEvidenceType;
  /** Notas da evidência (Trecho, Falha e afins); as chaves vêm da leitura da fila (TASK-22). */
  notes: Record<string, string>;
  /** Itens do `Deve:` na ordem; ausente ou vazia sem `Deve:`, conferida como antes (SPEC-105, RF-42). */
  must?: string[];
  hash: string;
  verdict?: MachineVerdict | null;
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
/** Os prints aprovados pela máquina que o usuário ainda não olhou. */
export const LATER_URL = '/api/conferencia?lista=depois';

export function useConferenceQueue(version: number, later = false): Resource<ConferenceQueue> {
  return useResource<ConferenceQueue>(later ? LATER_URL : CONFERENCE_URL, version);
}
