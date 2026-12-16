import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { Tabs } from '../../ui/tabs/tabs';
import { defaultTab, knownTab, tabHref, TAB_PARAM, type ItemLevel, type TabFacts } from '../item-tabs';
import styles from './item-page.module.css';

export interface ItemTab {
  id: string;
  label: string;
  /** Contagem na pílula; sem ela, a pílula não tem número. */
  count?: number;
  panel: ReactNode;
}

export const countOf = (total: number): number | undefined => (total > 0 ? total : undefined);

function tabOfAddress(level: ItemLevel, anchors: Record<string, string>): string {
  const fromParam = knownTab(level, new URLSearchParams(window.location.search).get(TAB_PARAM));
  if (fromParam) return fromParam;
  const id = window.location.hash.replace(/^#/, '');
  return knownTab(level, anchors[id] ?? id) ?? '';
}

/** Aba pedida da página do item: a do endereço (`aba` ou âncora) ou a escolhida depois. */
export function useItemTabs(level: ItemLevel, anchors: Record<string, string> = {}) {
  const [wanted, setWanted] = useState(() => tabOfAddress(level, anchors));
  const fallback = useRef('');

  useEffect(() => {
    const onHashChange = () => {
      const id = tabOfAddress(level, anchors);
      if (id) setWanted(id);
    };
    const onPopState = () => setWanted(tabOfAddress(level, anchors));
    window.addEventListener('hashchange', onHashChange);
    window.addEventListener('popstate', onPopState);
    return () => {
      window.removeEventListener('hashchange', onHashChange);
      window.removeEventListener('popstate', onPopState);
    };
  }, [level, anchors]);

  const select = useCallback((tab: string) => {
    setWanted(tab);
    window.history.replaceState(window.history.state, '', tabHref(window.location.pathname, tab, fallback.current));
  }, []);

  return { wanted, select, fallback };
}

export type ItemTabsState = ReturnType<typeof useItemTabs>;

interface ItemTabsProps {
  state: ItemTabsState;
  level: ItemLevel;
  facts?: TabFacts;
  label: string;
  tabs: readonly (ItemTab | null)[];
}

/** Abas em pílula da página do item, uma aberta por vez; a aba nula não aparece. */
export function ItemTabs({ state, level, facts, label, tabs }: ItemTabsProps) {
  const list = tabs.filter((tab): tab is ItemTab => tab !== null);
  const preferred = defaultTab(level, facts);
  const first = list.some((tab) => tab.id === preferred) ? preferred : (list[0]?.id ?? '');
  const selected = list.some((tab) => tab.id === state.wanted) ? state.wanted : first;
  useEffect(() => {
    state.fallback.current = first;
  });
  return (
    <Tabs
      variant="pill"
      label={label}
      className={styles.itemTabs}
      value={selected}
      onChange={state.select}
      tabs={list.map((tab) => ({ id: tab.id, label: tab.label, count: tab.count, panel: <div className={styles.tabPanel}>{tab.panel}</div> }))}
    />
  );
}
