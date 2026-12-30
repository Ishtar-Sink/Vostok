/** Quantas evidências da tarefa estão em cada estado de conferência; `sem aval` não entra. */
export interface EvidenceCounts {
  a_conferir: number;
  nao_geradas: number;
  recusadas: number;
  conferidas: number;
  /** Testes manuais que não puderam ser feitos; ausente numa CLI anterior à SPEC-135. */
  bloqueadas?: number;
}

export interface TaskSummary {
  id: string;
  title: string;
  status: string;
  wave: string;
  profile: string;
  persona: string;
  model: string;
  depends_on: string;
  covers: string;
  type: string;
  description: string;
  check_result?: string;
  waiting_on?: string;
  waiting_reason?: string;
  closes_after?: string;
  pending_reviews?: number;
  /** Ausente numa CLI anterior à SPEC-117. */
  evidence_counts?: EvidenceCounts;
  /** Data ISO da entrada no status atual; vazia sem registro; ausente numa CLI anterior à SPEC-117. */
  status_since?: string;
}
