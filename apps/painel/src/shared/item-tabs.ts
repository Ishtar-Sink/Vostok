export type ItemLevel = 'project' | 'spec' | 'story' | 'task';

/** As abas de cada nível, na ordem da página; o valor é o `aba` do endereço do item. */
export const ITEM_TABS: Record<ItemLevel, readonly string[]> = {
  project: ['specs', 'documento', 'pendencias', 'conducao', 'dados'],
  spec: ['tarefas', 'documento', 'plano', 'evidencias', 'conducao', 'dados'],
  story: ['resumo', 'tarefas', 'conducao'],
  task: ['resumo', 'entrega', 'evidencias', 'mudancas', 'agente', 'conducao', 'dados'],
};

export const TAB_PARAM = 'aba';

/** A aba pedida no endereço, ou `null` quando o valor não é aba daquele nível. */
export function knownTab(level: ItemLevel, value: string | null): string | null {
  return ITEM_TABS[level].find((tab) => tab === value) ?? null;
}

export interface TabFacts {
  hasTasks?: boolean;
  awaitsReview?: boolean;
}

/** A aba aberta sem `aba` no endereço: a do contrato de cada nível. */
export function defaultTab(level: ItemLevel, facts: TabFacts = {}): string {
  if (level === 'project') return 'specs';
  if (level === 'spec') return facts.hasTasks ? 'tarefas' : 'documento';
  if (level === 'story') return 'resumo';
  return facts.awaitsReview ? 'evidencias' : 'resumo';
}

/** Endereço do item com a aba; a aba padrão não entra no endereço. */
export function tabHref(path: string, tab: string, fallback: string): string {
  return tab === fallback ? path : `${path}?${TAB_PARAM}=${tab}`;
}
