import { useId } from 'react';
import styles from './review-checklist.module.css';
import type { ReviewChecklistProps, ReviewValue } from './review-checklist.types';

export type { ReviewChecklistProps, ReviewItem, ReviewLabels, ReviewValue } from './review-checklist.types';

const OPTIONS = [
  { value: 'ok', tone: 'toneSuccess' },
  { value: 'fail', tone: 'toneDanger' },
  { value: 'na', tone: 'toneNeutral' },
  { value: 'blocked', tone: 'toneWarning' },
] as const;

const DEFAULT_LABELS: Record<ReviewValue, string> = { ok: 'Ok', fail: 'Falhou', na: 'N/A', blocked: 'Bloqueado' };

export function ReviewChecklist({ label, items, onChange, labels, blockable = false, className, ...rest }: ReviewChecklistProps) {
  const base = useId();
  const texts = { ...DEFAULT_LABELS, ...labels };
  const options = OPTIONS.filter(({ value }) => blockable || value !== 'blocked');
  return (
    <ul {...rest} aria-label={label} className={[styles.root, className].filter(Boolean).join(' ')}>
      {items.map((item) => (
        <li key={item.id} className={styles.item}>
          <div id={`${base}-${item.id}`} className={styles.context}>
            {item.text}
          </div>
          {item.source ? <span className={styles.source}>{item.source}</span> : null}
          <div role="group" aria-labelledby={`${base}-${item.id}`} className={styles.actions}>
            {options.map((option) => (
              <button
                type="button"
                key={option.value}
                aria-pressed={item.value === option.value}
                disabled={item.locked}
                className={[styles.option, styles[option.tone]].join(' ')}
                onClick={() => onChange(item.id, item.value === option.value ? null : option.value)}
              >
                {texts[option.value]}
              </button>
            ))}
          </div>
          {item.extra}
        </li>
      ))}
    </ul>
  );
}
