import { TextField } from '../../../ui/text-field/text-field';
import styles from './fields.module.css';

/** Campo de texto de uma linha, com o rótulo ligado e o erro em `role="alert"`. */
export function TextInput({ label, hideLabel, value, error, mono, onChange }: {
  label: string;
  hideLabel?: boolean;
  value: string;
  error?: string;
  mono?: boolean;
  onChange: (valor: string) => void;
}) {
  return <TextField label={label} hideLabel={hideLabel} value={value} error={error} spellCheck={false} className={mono ? styles.mono : undefined} onChange={(event) => onChange(event.currentTarget.value)} />;
}
