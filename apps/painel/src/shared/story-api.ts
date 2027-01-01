/** Estado calculado da história. */
export type StoryState =
  | 'cancelled'
  | 'accepted'
  | 'ready'
  | 'rejected'
  | 'in_progress'
  | 'held'
  | 'planned';

/** Situação de uma evidência da história. */
export type StorySituation =
  | 'blocked'
  | 'to_test'
  | 'rejected'
  | 'absent'
  | 'accepted'
  | 'unseen'
  | 'machine'
  | 'failed'
  | 'to_review'
  | 'generated';

export interface StorySummary {
  id: string;
  title: string;
  state: StoryState;
  order: number;
  /** Tarefas concluídas. */
  done: number;
  /** Tarefas não canceladas. */
  total: number;
  depends_on: string[];
  /** Se é a história da vez. */
  current: boolean;
}

export interface StoryProofRef {
  task: string;
  id: string;
}

export interface StoryCriterion {
  given: string;
  when: string;
  then: string;
  tests: { id: string; evidences: StoryProofRef[] }[];
}

export interface StoryTask {
  id: string;
  title: string;
  status: string;
  covers: string[];
  /** Vazio na tarefa que não foi cancelada. */
  cancel_reason: string;
  /** O que foi executado e os problemas encontrados; vazios antes de a entrega ser escrita. */
  executed: string;
  problems: string;
}

export interface StoryEvidence extends StoryProofRef {
  file: string;
  title: string;
  kind: string;
  covers: string[];
  situation: StorySituation;
}

export interface StoryDecision {
  result: 'accepted' | 'rejected' | 'voided';
  at: string;
  version: string;
  /** Vazia no aceite anulado, que ninguém decidiu. */
  origin: 'chat' | 'painel' | '';
  words: string;
  tasks: string[];
}

export interface StoryDetail extends StorySummary {
  value: string;
  criteria: StoryCriterion[];
  tasks: StoryTask[];
  evidences: StoryEvidence[];
  /** Prints que só a máquina aprovou. */
  to_look: (StoryProofRef & { title: string })[];
  decisions: StoryDecision[];
  /** Versão mostrada, que volta no aceite e na recusa. */
  version: string;
  /** O que impede o aceite; a recusa não depende disto. */
  blockers: string[];
  resume_phrase: string;
}

/** Resposta do aceite e da recusa. */
export interface StoryDecided extends StoryDetail {
  spec_status: string;
  /** Histórias que só esperavam por esta. */
  released: string[];
  /** Tarefas reabertas pela recusa. */
  reopened: string[];
}
