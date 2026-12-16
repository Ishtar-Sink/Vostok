import { TextField } from '../../../ui/text-field/text-field';
import styles from './fields.module.css';

export const COLOR_PATTERN = /^#[0-9a-fA-F]{6}$/;

/** Cor com seletor, texto `#rrggbb` e prévia que acompanha a digitação. */
export function ColorInput({ label, hideLabel, value, error, allowEmpty, onChange }: {
  label: string;
  hideLabel?: boolean;
  value: string;
  error?: string;
  allowEmpty?: boolean;
  onChange: (valor: string) => void;
}) {
  const valid = COLOR_PATTERN.test(value);
  const empty = value === '';
  const formatError = !valid && !(allowEmpty && empty) ? 'Use o formato #rrggbb.' : undefined;
  const shown = error ?? formatError;
  const previewLabel = valid ? `Prévia da cor ${value}` : empty && allowEmpty ? 'Vazio: usa a cor do harness' : 'Sem prévia';
  return (
    <div className={styles.field}>
      <div className={styles.row}>
        <TextField label={label} hideLabel={hideLabel} value={value} error={shown} spellCheck={false} className={styles.mono} onChange={(event) => onChange(event.currentTarget.value)} />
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
    </div>
  );
}
