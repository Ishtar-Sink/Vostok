import { SelectField } from '../../../ui/select-field/select-field';

/** Seleção entre as opções de uma chave. */
export function SelectInput({ label, hideLabel, value, options, error, onChange }: {
  label: string;
  hideLabel?: boolean;
  value: string;
  options: string[];
  error?: string;
  onChange: (valor: string) => void;
}) {
  const all = options.includes(value) ? options : [value, ...options];
  return <SelectField label={label} hideLabel={hideLabel} value={value} options={all.map((item) => ({ value: item, label: item }))} error={error} onChange={onChange} />;
}
