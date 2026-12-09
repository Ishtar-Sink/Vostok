export interface ShortcutItem {
  /** Teclas do atalho, na ordem em que são pressionadas. */
  keys: readonly string[];
  /** O que o atalho faz. */
  description: string;
}

export interface ShortcutLegendProps {
  /** Nome acessível da lista. */
  label: string;
  items: readonly ShortcutItem[];
  /** `inline` quebra em linha; `grid` alinha teclas e descrições em colunas. */
  layout?: 'inline' | 'grid';
}
