import type { ReactNode } from 'react';

export interface TreeNode {
  /** Identificador estável do nó, usado como chave e entregue aos chamados. */
  id: string;
  /** Rótulo visível do nó; a busca pela primeira letra usa o começo dele. */
  label: string;
  /** Ícone em SVG inline, antes do rótulo. */
  icon?: ReactNode;
  /** Selo ao lado do rótulo (ex.: a contagem de itens). */
  badge?: ReactNode;
  /** Texto secundário no fim da linha. */
  meta?: ReactNode;
  /** Endereço do nó; com ele, o rótulo vira link. */
  href?: string;
  /** Nós filhos; só um nó com filhos pode abrir e fechar. */
  children?: readonly TreeNode[];
}

/** Desenha o link do nó com o roteador do produto, repassando as props recebidas. */
export type RenderTreeLink = (
  node: TreeNode,
  props: { className: string; 'aria-current'?: 'page'; children: ReactNode },
) => ReactNode;

export interface TreeViewProps {
  /** Nome acessível da árvore. */
  label: string;
  /** Nós da raiz. */
  nodes: readonly TreeNode[];
  /** `id` dos nós abertos. */
  expanded: readonly string[];
  /** Chamado com a lista nova de nós abertos. */
  onExpandedChange: (ids: string[]) => void;
  /** `id` do nó selecionado, marcado com `aria-selected`. */
  selected?: string;
  /** Chamado com o `id` do nó escolhido pelo clique ou pelo Enter. */
  onSelect?: (id: string) => void;
  /** Desenha cada link com o roteador do produto; sem ele, um `<a href>` simples. */
  renderLink?: RenderTreeLink;
}
