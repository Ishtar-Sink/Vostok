import { useId } from 'react';
import type { ComponentPropsWithoutRef } from 'react';
import styles from './pane-tabs.module.css';

export interface PaneTab {
  id: string;
  label: string;
  /** `id` do painel que a aba controla. */
  controls: string;
}

export interface PaneTabsProps extends Omit<ComponentPropsWithoutRef<'div'>, 'onChange' | 'children'> {
  label: string;
  tabs: readonly PaneTab[];
  value: string;
  onChange: (id: string) => void;
}

/** Abas que escolhem o painel visível; quem usa mostra e esconde os painéis. */
export function PaneTabs({ label, tabs, value, onChange, className, ...rest }: PaneTabsProps) {
  const base = useId();
  return (
    <div {...rest} role="tablist" aria-label={label} data-pane-tabs="" className={[styles.root, className].filter(Boolean).join(' ')}>
      {tabs.map((tab) => (
        <button
          type="button"
          role="tab"
          key={tab.id}
          id={`${base}-tab-${tab.id}`}
          aria-selected={tab.id === value}
          aria-controls={tab.controls}
          onClick={() => onChange(tab.id)}
        >
          {tab.label}
        </button>
      ))}
    </div>
  );
}
