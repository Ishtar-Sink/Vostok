import type { ComponentPropsWithRef, ReactNode } from 'react';

/** Tamanho do texto: `base` (16 px) ou `reading` (18 px). */
export type ProseSize = 'base' | 'reading';

export interface ProseProps extends Omit<ComponentPropsWithRef<'div'>, 'children'> {
  /** Markdown a renderizar. Sem ele, o `Prose` só estiliza os `children`. */
  markdown?: string;
  /** Conteúdo já em React, estilizado quando não há `markdown`. */
  children?: ReactNode;
  /** Tamanho do texto. Padrão: `base`. */
  size?: ProseSize;
}
