/** Quantas evidências da tarefa estão em cada estado de conferência; `sem aval` não entra. */
export interface EvidenceCounts {
  a_conferir: number;
  nao_geradas: number;
  recusadas: number;
  conferidas: number;
  /** Testes manuais que não puderam ser feitos; ausente numa CLI anterior à SPEC-135. */
  bloqueadas?: number;
}

/** Quantas subtarefas da tarefa estão feitas. */
export interface SubtaskCount {
  done: number;
  total: number;
  /** A lista curta do resumo; ausente numa CLI anterior à SPEC-136. */
  items?: SubtaskBrief[];
}

export type SubtaskStatus = 'pending' | 'in_progress' | 'blocked' | 'done' | 'cancelled';

export interface SubtaskBrief {
  id: string;
  title: string;
  status: SubtaskStatus;
}

export interface Subtask extends SubtaskBrief {
  /** Vazia na lista sem descrição. */
  description: string;
  kind: 'teste' | 'prova';
  /** O que falta na subtarefa da vez; `null` nas outras. */
  stage: 'teste' | 'codigo' | null;
  command: string;
  steps: string[];
  before_exit: number | null;
  after_exit: number | null;
  test_changed: boolean;
  /** Por que não há teste; só na prova. */
  reason: string | null;
  delivery: string | null;
  started_at: string | null;
  done_at: string | null;
}

export interface SubtaskList extends SubtaskCount {
  /** ID da próxima; `null` com todas feitas. */
  current: string | null;
  items: Subtask[];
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
  /** Ausente na tarefa sem subtarefas. */
  subtasks?: SubtaskCount;
  /** ID da história; ausente na tarefa avulsa. */
  story?: string;
}
