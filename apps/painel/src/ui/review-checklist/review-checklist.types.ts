import type { ComponentPropsWithoutRef, ReactNode } from 'react';

export type ReviewValue = 'ok' | 'fail' | 'na' | 'blocked';

export interface ReviewItem {
  /** Identificador estável do item. */
  id: string;
  /** Texto do que deve acontecer; nomeia o grupo de botões. */
  text: ReactNode;
  /** Valor escolhido; `null` quando ainda não há decisão. */
  value: ReviewValue | null;
  /** Selo de origem da decisão (por exemplo, quem decidiu). */
  source?: ReactNode;
  /** Trava o item que o oráculo já decidiu. */
  locked?: boolean;
  /** Conteúdo abaixo dos botões, como a nota do item. */
  extra?: ReactNode;
}

export type ReviewLabels = Partial<Record<ReviewValue, string>>;

export interface ReviewChecklistProps extends Omit<ComponentPropsWithoutRef<'ul'>, 'onChange' | 'children'> {
  /** Nome acessível da lista. */
  label: string;
  /** Itens a conferir. */
  items: readonly ReviewItem[];
  /** Chamada com o id e o valor; repetir o clique no valor atual envia `null`. */
  onChange: (id: string, value: ReviewValue | null) => void;
  /** Oferece a quarta opção, para o que não pôde ser testado. */
  blockable?: boolean;
  /** Textos dos botões; o que faltar usa o padrão. */
  labels?: ReviewLabels;
}
