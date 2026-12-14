import type { ReactNode } from 'react';

export interface BreadcrumbItem {
  /** Identificador estável do nível, usado como chave. */
  id: string;
  /** Rótulo visível do nível. */
  label: string;
  /** Endereço do nível; sem ele, o nível aparece como texto. */
  href?: string;
  /** Elemento ao lado do rótulo (ex.: um ícone ou um selo). */
  adornment?: ReactNode;
}

/** Desenha o link do nível com o roteador do produto, repassando as props recebidas. */
export type RenderBreadcrumbLink = (
  item: BreadcrumbItem,
  props: { className: string; children: ReactNode },
) => ReactNode;

export interface BreadcrumbsProps {
  /** Níveis da trilha, do mais alto ao atual; o último é a página atual. */
  items: readonly BreadcrumbItem[];
  /** Acima disso, os níveis do meio vão para o botão `…`. Padrão: `4`. */
  maxItems?: number;
  /** Com false, o primeiro nível não fica fixo: o que passa de maxItems (mínimo 1) vai todo para o botão com reticências, e ficam só os últimos maxItems níveis. Padrão: true. */
  keepFirst?: boolean;
  /** Desenha cada link com o roteador do produto; sem ele, um `<a href>` simples. */
  renderLink?: RenderBreadcrumbLink;
  /** Textos visíveis e nomes acessíveis. Padrão: `{ navigation: 'Trilha', more: 'Mais níveis' }`. */
  labels?: Partial<{ navigation: string; more: string }>;
}
