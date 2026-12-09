import type { CodeBlockProps } from '../code-block/code-block.types';

export type CodeCompareSide = CodeBlockProps & {
  /** Rótulo visível que também nomeia a região do lado. */
  label: string;
};

export interface CodeCompareProps {
  before?: CodeCompareSide;
  after: CodeCompareSide;
  /** `auto` empilha em tela estreita e divide em tela larga. */
  layout?: 'auto' | 'side' | 'stacked';
}
