import { useId } from 'react';
import styles from './fields.module.css';

export const COLOR_PATTERN = /^#[0-9a-fA-F]{6}$/;

/** Cor com seletor, texto `#rrggbb` e prévia que acompanha a digitação. */
export function ColorInput({ label, value, error, allowEmpty, onChange }: {
  label: string;
  value: string;
  error?: string;
  allowEmpty?: boolean;
  onChange: (valor: string) => void;
}) {
  const base = useId();
  const errorId = `${base}-error`;
  const valid = COLOR_PATTERN.test(value);
  const empty = value === '';
  const formatError = !valid && !(allowEmpty && empty) ? 'Use o formato #rrggbb.' : undefined;
  const shown = error ?? formatError;
  const previewLabel = valid ? `Prévia da cor ${value}` : empty && allowEmpty ? 'Vazio: usa a cor do harness' : 'Sem prévia';
  return (
    <div className={styles.field}>
      <label htmlFor={`${base}-input`} className={styles.label}>{label}</label>
      <div className={styles.row}>
        <input
          id={`${base}-input`}
          type="text"
          className={[styles.control, styles.mono].join(' ')}
          value={value}
          spellCheck={false}
          aria-invalid={shown ? true : undefined}
          aria-describedby={shown ? errorId : undefined}
          onInput={(event) => onChange(event.currentTarget.value)}
        />
        <input
          type="color"
          className={styles.picker}
          aria-label={`Seletor de cor: ${label}`}
          value={valid ? value.toLowerCase() : '#000000'}
          onInput={(event) => onChange(event.currentTarget.value)}
        />
        <span
          role="img"
          aria-label={valid ? `Prévia da cor ${value}` : previewLabel}
          title={previewLabel}
          className={[styles.preview, valid ? '' : styles.previewEmpty].filter(Boolean).join(' ')}
          style={valid ? { background: value } : undefined}
        />
      </div>
      {valid ? null : <span className={styles.previewNote}>{previewLabel}</span>}
      {shown ? <p id={errorId} role="alert" className={styles.error}>{shown}</p> : null}
    </div>
  );
}
