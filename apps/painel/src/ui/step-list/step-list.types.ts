import type { ReactNode } from 'react';

/** Estado de um passo; sempre acompanhado de um texto, para não depender só da cor. */
export type StepState = 'pending' | 'done' | 'attention' | 'failed' | 'skipped' | 'blocked';

export interface StepItem {
  /** Identificador estável do passo, entregue ao `onSelect`. */
  id: string;
  /** Rótulo visível do passo. */
  label: string;
  /** Texto secundário ao lado do rótulo (ex.: a posição ou o resumo). */
  meta?: string;
  /** Estado do passo, que define a marca e a cor. */
  state: StepState;
  /** Texto do estado, lido junto com o rótulo (ex.: `Concluído`). */
  stateLabel: string;
}

export interface StepGroup {
  /** Identificador estável do grupo, usado como chave. */
  id: string;
  /** Título do grupo, acima dos passos. */
  label: string;
  /** Passos do grupo, na ordem em que aparecem. */
  items: readonly StepItem[];
}

export interface StepListProps {
  /** Nome acessível da navegação. */
  label: string;
  /** Grupos de passos. */
  groups: readonly StepGroup[];
  /** `id` do passo atual, marcado com `aria-current="step"`. */
  current: string;
  /** Chamado com o `id` do passo escolhido. */
  onSelect: (id: string) => void;
  /** `full` mostra a lista inteira; `rail` mostra só as marcas. Padrão: `full`. */
  mode?: 'full' | 'rail';
  /** Conteúdo acima dos grupos (ex.: filtros). */
  header?: ReactNode;
}
