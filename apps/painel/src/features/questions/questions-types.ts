export type QuestionState = 'pendente' | 'respondida' | 'bloqueada' | 'nao_se_aplica' | 'rever';

export interface QuestionOption {
  id: string;
  rotulo: string;
  consequencia: string;
}

export interface QuestionReply {
  opcao: string;
  texto: string;
  comentario: string;
  origem: 'chat' | 'painel';
  data: string;
}

export interface Question {
  id: string;
  escopo: string;
  sha256: string;
  rodada: number;
  estado: QuestionState;
  motivo: string;
  titulo: string;
  decide: string;
  opcoes: QuestionOption[];
  recomendada: string;
  porque: string;
  hoje?: string;
  spec_preve?: string;
  sugerido_em?: string;
  codigo?: { antes: string; depois: string; linguagem?: string };
  exemplo?: string;
  specs?: string[];
  depende?: { pergunta: string; opcao?: string };
  vigente: QuestionReply | null;
  historico: QuestionReply[];
}

export interface QuestionsDocument {
  escopo: string;
  arquivo: string;
  decisoes: string;
  sha256: string;
  total: number;
  pendentes: number;
  proxima: string | null;
  perguntas: Question[];
  herdadas: Question[];
}
