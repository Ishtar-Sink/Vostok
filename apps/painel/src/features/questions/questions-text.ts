import type { QuestionKind } from './questions-rules';

export const KIND_LABEL: Record<QuestionKind, string> = {
  recomendada: 'Recomendada',
  outra: 'Outra opção',
  outro: 'Outro',
  pendente: 'Pendente',
  bloqueada: 'Bloqueada',
  nao_se_aplica: 'Não se aplica',
  rever: 'Rever',
};

export const FILTER_LABEL = {
  todas: 'Todas',
  pendentes: 'Pendentes',
  respondidas: 'Respondidas',
  comentario: 'Com comentário',
} as const;

export const openingTitle = (total: number, specs: number) =>
  `${total} ${total === 1 ? 'pergunta' : 'perguntas'} de ${specs} ${specs === 1 ? 'spec' : 'specs'}`;

export const placesText = (arquivo: string, decisoes: string) =>
  `Cada resposta grava na hora em ${arquivo} e é registrada em ${decisoes}, com a origem (painel ou chat). Pare quando quiser: o chat continua da próxima pergunta sem resposta.`;

export const EMPTY_TITLE = 'Nenhuma pergunta aberta';
export const emptyText = (escopo: string) => `O escopo ${escopo} não tem perguntas de refinamento agora. Peça no chat: refine a ${escopo}.`;
export const NOT_FOUND_TITLE = 'Escopo não encontrado';
export const notFoundText = (escopo: string) => `Não há ${escopo} nesta pasta.`;
export const QUESTION_NOT_FOUND = 'Pergunta não encontrada';
export const OTHER_ERROR = 'Escreva a sua resposta: "Outro" não vale sem texto.';

export const blockedTitle = (motivo: string) => `Bloqueada: ${motivo}`;
export const reverTitle = (motivo: string) => `Rever: ${motivo}`;
export const blockedLink = (id: string) => `Responder a ${id} primeiro`;
export const NA_TITLE = 'Não se aplica';
export const NA_TEXT = 'Ela sai da contagem e fica visível, riscada.';
export const NA_KEPT = 'A resposta antiga continua guardada.';
export const reverText = (rotuloAntigo: string) => `A resposta antiga (${rotuloAntigo}) foi mantida. Escolha uma opção para confirmar ou trocar.`;
export const sharedText = (specs: string[]) => `Vale para ${specs.join(', ')}. A resposta é dada uma vez e se aplica a todas.`;
export const inheritedText = (escopo: string) => `Pergunta do projeto ${escopo}: a resposta grava no arquivo dele.`;
export const NO_SAVE = 'Ainda sem resposta';
export const CONCLUDE_OFF = 'Desligado: há pergunta pendente ou em "rever".';
export const CONCLUDED_TITLE = 'Refinamento concluído no painel';
export const CONCLUDED_HINT = 'Copie a frase e envie no chat.';
export const concludedPhrase = (escopo: string) => `continue o refinamento da ${escopo}`;
