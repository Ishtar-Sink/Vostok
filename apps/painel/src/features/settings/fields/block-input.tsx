import { TextAreaField } from '../../../ui/text-area-field/text-area-field';
import styles from './fields.module.css';

const BLOCK_ROWS_MAX = 8;
const rowsOf = (text: string): number => Math.min(BLOCK_ROWS_MAX, Math.max(3, text.split('\n').length));

/** Texto de várias linhas, do bloco e do YAML fora do formato conhecido. */
export function BlockInput({ label, hideLabel, value, error, notice, onChange }: {
  label: string;
  hideLabel?: boolean;
  value: string;
  error?: string;
  notice?: string;
  onChange: (valor: string) => void;
}) {
  return <TextAreaField label={label} hideLabel={hideLabel} value={value} help={notice} error={error} rows={rowsOf(value)} spellCheck={false} className={styles.mono} onChange={(event) => onChange(event.currentTarget.value)} />;
}
