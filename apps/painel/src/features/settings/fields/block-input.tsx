import { TextAreaField } from '../../../ui/text-area-field/text-area-field';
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
  return <TextAreaField label={label} value={value} help={notice} error={error} rows={rowsOf(value)} spellCheck={false} className={styles.mono} onChange={(event) => onChange(event.currentTarget.value)} />;
}
