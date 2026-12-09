import type { ReactNode } from 'react';

export type TimelineTone = 'neutral' | 'accent' | 'info' | 'success' | 'warning' | 'danger';

export interface TimelineItem {
  /** Texto da hora ou data, já formatado. */
  time: string;
  title: string;
  description?: string;
  tone?: TimelineTone;
  /** Ícone dentro do marcador. */
  icon?: ReactNode;
  /** Conteúdo extra abaixo da descrição (ex.: um botão). */
  adornment?: ReactNode;
}

export interface TimelineProps {
  /** Nome acessível da lista. */
  label: string;
  /** Itens do mais novo para o mais antigo. */
  items: readonly TimelineItem[];
  /** `newest` mantém a ordem recebida; `oldest` a inverte. */
  order?: 'newest' | 'oldest';
}
