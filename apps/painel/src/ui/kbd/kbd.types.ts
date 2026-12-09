import type { ComponentPropsWithRef } from 'react';

export interface KbdProps extends ComponentPropsWithRef<'kbd'> {
  /** Texto da tecla, como aparece no teclado (ex.: `Esc`, `Ctrl`). */
  children: string;
}
