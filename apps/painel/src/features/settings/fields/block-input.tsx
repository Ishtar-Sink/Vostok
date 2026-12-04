import { useId } from 'react';
import styles from './fields.module.css';

const rowsOf = (text: string): number => Math.min(12, Math.max(3, text.split('\n').length));

/** Texto de várias linhas, do bloco e do YAML fora do formato conhecido. */
export function BlockInput({ label, value, error, notice, onChange }: {
  label: string;
  value: string;
  error?: string;
  notice?: string;
  onChange: (valor: string) => void;
}) {
  const base = useId();
  const errorId = `${base}-error`;
  const noticeId = `${base}-notice`;
  const described = [notice ? noticeId : null, error ? errorId : null].filter(Boolean).join(' ');
  return (
    <div className={styles.field}>
      <label htmlFor={`${base}-input`} className={styles.label}>{label}</label>
      {notice ? <p id={noticeId} className={styles.notice}>{notice}</p> : null}
      <textarea
        id={`${base}-input`}
        className={[styles.control, styles.mono, styles.block].join(' ')}
        rows={rowsOf(value)}
        value={value}
        spellCheck={false}
        aria-invalid={error ? true : undefined}
        aria-describedby={described || undefined}
        onInput={(event) => onChange(event.currentTarget.value)}
      />
      {error ? <p id={errorId} role="alert" className={styles.error}>{error}</p> : null}
    </div>
  );
}
