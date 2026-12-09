import type { ComponentPropsWithRef } from 'react';

export type SegmentedTone = 'neutral' | 'success' | 'danger';

export interface SegmentedOption {
  value: string;
  label: string;
  /** Tom que pinta a opção quando ela está escolhida. */
  tone?: SegmentedTone;
}

export interface SegmentedFieldProps extends Omit<
  ComponentPropsWithRef<'fieldset'>,
  'onChange' | 'onBlur' | 'children'
> {
  /** Rótulo visível do grupo (a legenda do `<fieldset>`). */
  label: string;
  /** Opções exibidas como segmentos. */
  options: readonly SegmentedOption[];
  /** Valor da opção escolhida. */
  value: string;
  /** Chamada com o valor da opção escolhida. */
  onChange: (value: string) => void;
  /** Chamada quando um segmento perde o foco. */
  onBlur?: () => void;
  /** Nome dos rádios; sem ele, um nome gerado agrupa as opções. */
  name?: string;
  /** Mensagem de erro; aparece com `role="alert"` ligada ao grupo. */
  error?: string;
  /** Texto de ajuda abaixo do grupo. */
  help?: string;
}
