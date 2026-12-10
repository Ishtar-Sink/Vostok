import { SelectField } from '../../../ui/select-field/select-field';

/** Seleção entre as opções de uma chave. */
export function SelectInput({ label, value, options, error, onChange }: {
  label: string;
  value: string;
  options: string[];
  error?: string;
  onChange: (valor: string) => void;
}) {
  const all = options.includes(value) ? options : [value, ...options];
  return <SelectField label={label} value={value} options={all.map((item) => ({ value: item, label: item }))} error={error} onChange={onChange} />;
}
