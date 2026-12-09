import type { ReactNode } from 'react';
import styles from './step-list.module.css';
import type { StepItem, StepListProps, StepState } from './step-list.types';

const STATE_ICONS: Record<StepState, ReactNode> = {
  pending: <circle cx="8" cy="8" r="4.5" />,
  done: <path d="M3.5 8.5 6.5 11.5 12.5 4.5" />,
  attention: <path d="M8 3.5v5.5M8 12v.5" />,
  failed: <path d="M4.5 4.5l7 7M11.5 4.5l-7 7" />,
  skipped: <path d="M4 8h8" />,
  blocked: (
    <>
      <rect x="4" y="7" width="8" height="6" rx="1" />
      <path d="M5.5 7V5.5a2.5 2.5 0 0 1 5 0V7" />
    </>
  ),
};

function StateMark({ state }: { state: StepState }) {
  return (
    <span className={styles.mark} data-state={state} aria-hidden="true">
      <svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
        {STATE_ICONS[state]}
      </svg>
    </span>
  );
}

interface StepButtonProps {
  item: StepItem;
  current: boolean;
  rail: boolean;
  onSelect: (id: string) => void;
}

function StepButton({ item, current, rail, onSelect }: StepButtonProps) {
  const text = rail ? styles.visuallyHidden : styles.text;
  return (
    <button
      type="button"
      className={styles.step}
      data-state={item.state}
      aria-current={current ? 'step' : undefined}
      title={rail ? item.label : undefined}
      onClick={() => {
        onSelect(item.id);
      }}
    >
      <StateMark state={item.state} />
      <span className={text}>{item.label}</span>
      {/* Os espaços separam rótulo, meta e estado no nome acessível. */}
      {' '}
      {item.meta === undefined ? null : (
        <>
          <span className={rail ? styles.visuallyHidden : styles.meta}>{item.meta}</span>{' '}
        </>
      )}
      <span className={styles.visuallyHidden}>{item.stateLabel}</span>
    </button>
  );
}

/** Lista de passos agrupados, com a marca de estado de cada um; `rail` deixa só as marcas. */
export function StepList({ label, groups, current, onSelect, mode = 'full', header }: StepListProps) {
  const rail = mode === 'rail';
  return (
    <nav aria-label={label} className={styles.root} data-mode={mode}>
      {header === undefined ? null : <div className={styles.header}>{header}</div>}
      {groups.map((group) => (
        <div key={group.id} className={styles.group} role="group" aria-label={group.label}>
          <h3 className={rail ? styles.visuallyHidden : styles.groupTitle}>{group.label}</h3>
          <ul className={styles.list}>
            {group.items.map((item) => (
              <li key={item.id}>
                <StepButton item={item} current={item.id === current} rail={rail} onSelect={onSelect} />
              </li>
            ))}
          </ul>
        </div>
      ))}
    </nav>
  );
}
