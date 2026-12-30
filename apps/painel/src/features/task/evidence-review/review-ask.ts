import type { ConfirmPopoverTone } from '../../../ui/confirm-popover/confirm-popover';
import { rejectHint, type MarksState } from './review-marks';

export type ReviewAction = 'aceitar' | 'recusar' | 'bloquear' | 'retirar';
export type DecisionAction = Exclude<ReviewAction, 'retirar'>;
export type Notes = Readonly<Record<string, string>>;

export interface AskTexts {
  title: string;
  description: string;
  fieldLabel: string;
  placeholder: string;
  confirmLabel: string;
  tone: ConfirmPopoverTone;
  required: boolean;
}

const ASK: Record<ReviewAction, AskTexts> = {
  aceitar: {
    title: 'Aceitar a evidência',
    description: 'Observação opcional: fica registrada como aval.',
    fieldLabel: 'Observação',
    placeholder: 'Ex.: a tela bate com o layout aprovado',
    confirmLabel: 'Aceitar',
    tone: 'primary',
    required: false,
  },
  recusar: {
    title: 'Recusar a evidência',
    description: 'Motivo obrigatório: é o que o agente corrige.',
    fieldLabel: 'Motivo da recusa',
    placeholder: 'O que está errado ou falta',
    confirmLabel: 'Recusar',
    tone: 'danger',
    required: true,
  },
  bloquear: {
    title: 'Bloquear o teste',
    description: 'Motivo obrigatório: diz o que impede o teste. A tarefa espera até o bloqueio ser retirado.',
    fieldLabel: 'Motivo do bloqueio',
    placeholder: 'Ex.: falta o aparelho de teste',
    confirmLabel: 'Bloquear',
    tone: 'neutral',
    required: true,
  },
  retirar: {
    title: 'Retirar a decisão',
    description: 'Motivo obrigatório, fica no registro. A evidência volta para A conferir.',
    fieldLabel: 'Motivo da retirada',
    placeholder: 'Por que retirar',
    confirmLabel: 'Retirar',
    tone: 'neutral',
    required: true,
  },
};

const WITHDRAW_TEST = 'Motivo obrigatório, fica no registro. O teste volta a esperar resultado.';

export interface AskSource {
  state: MarksState;
  manual: boolean;
  /** Aviso de que a recusa reabre a tarefa; entra no começo da descrição da caixa. */
  reopens?: string;
}

/** Textos da caixa que confirma a decisão. */
export function askTexts(action: ReviewAction, { state, manual, reopens }: AskSource): AskTexts {
  const texts = ASK[action];
  if (action === 'retirar' && manual) return { ...texts, description: WITHDRAW_TEST };
  if (action !== 'recusar') return texts;
  const description = rejectHint(state) || texts.description;
  return { ...texts, description: reopens ? `${reopens} ${description}` : description };
}

function unexplained({ blocked }: MarksState, notes: Notes): string[] {
  return blocked.filter((item) => !notes[item]?.trim());
}

/** Por que o bloqueio está desligado; vazio quando está ligado. */
export function blockHint(state: MarksState, notes: Notes): string {
  const items = unexplained(state, notes);
  if (items.length === 0) return '';
  return items.length === 1 ? `Escreva o motivo do bloqueio do item ${items[0]}.` : `Escreva o motivo do bloqueio dos itens ${items.join(', ')}.`;
}

/** Motivo do bloqueio já preenchido com as notas dos itens bloqueados. */
export function blockReason({ blocked }: MarksState, notes: Notes): string {
  const texts = blocked.map((item) => ({ item, text: notes[item]?.trim() ?? '' }));
  return texts.length === 1 ? texts[0].text : texts.map(({ item, text }) => `${item}: ${text}`).join('; ');
}
