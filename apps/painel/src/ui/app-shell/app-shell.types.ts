import type { ComponentPropsWithRef, ReactNode } from 'react';
import type { SidebarProps } from './sidebar.types';
import type { TopbarProps } from './topbar.types';

/** Modo da área lateral direita: 320 px, 56 px ou sem a região. */
export type AsideMode = 'full' | 'rail' | 'hidden';

export interface AppShellProps extends ComponentPropsWithRef<'div'> {
  /** Props da `Sidebar`; a gaveta é controlada pelo próprio `AppShell`. */
  sidebar: Omit<SidebarProps, 'drawer' | 'open' | 'onClose'>;
  /** Props da `Topbar`; sem ela, a barra só aparece no modo gaveta, com o botão de menu. */
  topbar?: TopbarProps;
  /** Navegação abaixo de 720 px: gaveta com botão de menu ou barra inferior. Padrão: `drawer`. */
  mobileNav?: 'drawer' | 'bottom';
  /** Esconde toda a navegação (barra lateral, gaveta, barra inferior e link de pular). */
  hideNavigation?: boolean;
  /** Conteúdo da página, dentro do `<main>`. */
  children: ReactNode;
  /** Conteúdo da coluna à direita, abaixo da `Topbar`. Abaixo de 720 px a coluna não aparece. */
  aside?: ReactNode;
  /** Largura da coluna: `full` (320 px), `rail` (56 px) ou `hidden` (sem a região). Padrão: `full`. */
  asideMode?: AsideMode;
  /** Chamado com `rail` ou `full` pelo botão de recolher e expandir; sem ele, o botão não aparece. */
  onAsideModeChange?: (mode: AsideMode) => void;
  /** Nome acessível da região da coluna. */
  asideLabel?: string;
  /**
   * Textos visíveis e nomes acessíveis. Padrão: `Pular para o conteúdo`, `Abrir menu`,
   * `Recolher painel lateral` e `Expandir painel lateral`.
   */
  labels?: Partial<{
    skipToContent: string;
    openMenu: string;
    asideCollapse: string;
    asideExpand: string;
  }>;
}
