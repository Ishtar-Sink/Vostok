import { useId, useRef, useState } from 'react';
import type { ComponentPropsWithRef, KeyboardEvent, ReactNode } from 'react';
import styles from './tabs.module.css';

export interface TabItem {
  id: string;
  label: string;
  /** Contagem opcional, mostrada ao lado do rótulo; 0 também aparece. */
  count?: number;
  panel: ReactNode;
}

export interface TabsProps extends Omit<ComponentPropsWithRef<'div'>, 'onChange' | 'defaultValue'> {
  /** Nome acessível da lista de abas. */
  label: string;
  /** Abas e seus painéis. */
  tabs: readonly TabItem[];
  /** Aba ativa (controlado). */
  value?: string;
  /** Aba ativa inicial (não controlado). Padrão: a primeira. */
  defaultValue?: string;
  /** Chamado com o `id` da aba escolhida. */
  onChange?: (id: string) => void;
  /** Desenho das abas: sublinhado ou em pílula. Padrão: `underline`. */
  variant?: 'underline' | 'pill';
}

export function Tabs({
  label,
  tabs,
  value,
  defaultValue,
  onChange,
  variant = 'underline',
  ...rest
}: TabsProps) {
  const pill = variant === 'pill';
  const base = useId();
  const [internal, setInternal] = useState(defaultValue ?? tabs[0]?.id);
  const refs = useRef<Record<string, HTMLButtonElement | null>>({});
  const [focused, setFocused] = useState<string | undefined>(undefined);
  const selected = value ?? internal;
  const tabStop = focused ?? selected;

  function select(id: string) {
    setInternal(id);
    onChange?.(id);
  }

  function moveFocus(index: number) {
    const target = tabs[(index + tabs.length) % tabs.length];
    if (!target) return;
    setFocused(target.id);
    refs.current[target.id]?.focus();
  }

  function onKeyDown(event: KeyboardEvent, index: number) {
    const moves: Record<string, number> = {
      ArrowRight: index + 1,
      ArrowLeft: index - 1,
      Home: 0,
      End: tabs.length - 1,
    };
    const next = moves[event.key];
    if (next === undefined) return;
    event.preventDefault();
    moveFocus(next);
  }

  return (
    <div {...rest}>
      <div
        role="tablist"
        aria-label={label}
        className={pill ? [styles.list, styles.pillList].join(' ') : styles.list}
      >
        {tabs.map((tab, index) => {
          const active = tab.id === selected;
          return (
            <button
              key={tab.id}
              ref={(node) => {
                refs.current[tab.id] = node;
              }}
              type="button"
              role="tab"
              id={`${base}-tab-${tab.id}`}
              aria-selected={active}
              aria-controls={`${base}-panel-${tab.id}`}
              tabIndex={tab.id === tabStop ? 0 : -1}
              className={pill ? [styles.tab, styles.pill].join(' ') : styles.tab}
              onClick={() => {
                select(tab.id);
              }}
              onFocus={() => {
                setFocused(tab.id);
              }}
              onBlur={() => {
                setFocused(undefined);
              }}
              aria-label={tab.count === undefined ? undefined : `${tab.label} (${tab.count})`}
              onKeyDown={(event) => {
                onKeyDown(event, index);
              }}
            >
              {tab.label}
              {tab.count === undefined ? null : <span className={styles.count}>{tab.count}</span>}
            </button>
          );
        })}
      </div>
      {tabs.map((tab) => (
        <div
          key={tab.id}
          role="tabpanel"
          id={`${base}-panel-${tab.id}`}
          aria-labelledby={`${base}-tab-${tab.id}`}
          hidden={tab.id !== selected}
          className={styles.panel}
        >
          {tab.id === selected ? tab.panel : null}
        </div>
      ))}
    </div>
  );
}
