import type { ComponentPropsWithRef, ReactNode } from 'react';

export type PopoverPlacement = 'bottom-start' | 'bottom-end' | 'top-start' | 'top-end';

export interface PopoverProps extends Omit<ComponentPropsWithRef<'div'>, 'children' | 'title'> {
  /** Mostra a caixa. */
  open: boolean;
  /** Chamado no Esc, no clique fora e, com `closeOnScroll`, na rolagem. */
  onClose: () => void;
  /** Nome acessível da caixa. */
  label: string;
  /** Com ele a caixa vai para o `body`, fixa junto do elemento; sem ele, fica no lugar. */
  anchor?: HTMLElement | null;
  /** Padrão `bottom-start`; vira `top-*` sozinha se faltar espaço abaixo. */
  placement?: PopoverPlacement;
  /** Padrão `true`. */
  closeOnOutside?: boolean;
  /** Padrão `false`. */
  closeOnScroll?: boolean;
  children?: ReactNode;
}
