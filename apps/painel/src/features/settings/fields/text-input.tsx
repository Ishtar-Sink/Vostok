import { useId } from 'react';
import styles from './fields.module.css';

/** Campo de texto de uma linha, com o rótulo ligado e o erro em `role="alert"`. */
export function TextInput({ label, value, error, mono, onChange }: {
  label: string;
  value: string;
  error?: string;
  mono?: boolean;
  onChange: (valor: string) => void;
}) {
  const base = useId();
  const errorId = `${base}-error`;
  return (
    <div className={styles.field}>
      <label htmlFor={`${base}-input`} className={styles.label}>{label}</label>
      <input
        id={`${base}-input`}
        type="text"
        className={[styles.control, mono ? styles.mono : ''].filter(Boolean).join(' ')}
        value={value}
        spellCheck={false}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? errorId : undefined}
        onInput={(event) => onChange(event.currentTarget.value)}
      />
      {error ? <p id={errorId} role="alert" className={styles.error}>{error}</p> : null}
    </div>
  );
}
