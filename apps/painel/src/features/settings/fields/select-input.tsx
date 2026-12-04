import { useId } from 'react';
import styles from './fields.module.css';

/** Seleção entre as opções de uma chave. */
export function SelectInput({ label, value, options, error, onChange }: {
  label: string;
  value: string;
  options: string[];
  error?: string;
  onChange: (valor: string) => void;
}) {
  const base = useId();
  const errorId = `${base}-error`;
  const all = options.includes(value) ? options : [value, ...options];
  return (
    <div className={styles.field}>
      <label htmlFor={`${base}-input`} className={styles.label}>{label}</label>
      <select
        id={`${base}-input`}
        className={styles.control}
        value={value}
        aria-invalid={error ? true : undefined}
        aria-describedby={error ? errorId : undefined}
        onChange={(event) => onChange(event.currentTarget.value)}
      >
        {all.map((option) => <option key={option} value={option}>{option}</option>)}
      </select>
      {error ? <p id={errorId} role="alert" className={styles.error}>{error}</p> : null}
    </div>
  );
}
