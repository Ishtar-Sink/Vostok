import { useEffect, useState, type ReactNode } from 'react';
import { Tabs } from '../../ui/tabs/tabs';
import styles from './item-page.module.css';

export interface ItemTab {
  id: string;
  label: string;
  panel: ReactNode;
}

function tabOfHash(hashMap: Record<string, string>): string {
  const id = window.location.hash.replace(/^#/, '');
  return id ? (hashMap[id] ?? id) : '';
}

/** Aba pedida da página do item: a da âncora do endereço ou a escolhida depois. */
export function useItemTabs(hashMap: Record<string, string> = {}) {
  const [wanted, setWanted] = useState(() => tabOfHash(hashMap));

  useEffect(() => {
    const onHashChange = () => {
      const id = tabOfHash(hashMap);
      if (id) setWanted(id);
    };
    window.addEventListener('hashchange', onHashChange);
    return () => window.removeEventListener('hashchange', onHashChange);
  }, [hashMap]);

  return { wanted, select: setWanted };
}

export type ItemTabsState = ReturnType<typeof useItemTabs>;

/** Abas em pílula da página do item, uma aberta por vez; a aba nula não aparece. */
export function ItemTabs({ state, label, tabs }: { state: ItemTabsState; label: string; tabs: readonly (ItemTab | null)[] }) {
  const list = tabs.filter((tab): tab is ItemTab => tab !== null);
  const selected = list.some((tab) => tab.id === state.wanted) ? state.wanted : list[0]?.id;
  return (
    <Tabs
      variant="pill"
      label={label}
      className={styles.tabs}
      value={selected}
      onChange={state.select}
      tabs={list.map((tab) => ({ id: tab.id, label: tab.label, panel: <div className={styles.tabPanel}>{tab.panel}</div> }))}
    />
  );
}
