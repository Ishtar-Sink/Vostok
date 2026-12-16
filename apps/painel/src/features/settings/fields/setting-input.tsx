import type { CatalogSetting, CatalogValue } from '../../../shared/api';
import { SegmentedField } from '../../../ui/segmented-field/segmented-field';
import { NumberField } from '../../../ui/number-field/number-field';
import { Switch } from '../../../ui/switch/switch';
import { TagField } from '../../../ui/tag-field/tag-field';
import { BlockInput } from './block-input';
import { ColorInput } from './color-input';
import { CompositeInput } from './composite-input';
import styles from './fields.module.css';
import { PathInput } from './path-input';
import { SelectInput } from './select-input';
import { TextInput } from './text-input';

const OPTIONS_AS_SEGMENTS_MAX = 3;

const textOf = (value: CatalogValue) => (Array.isArray(value) ? value.join(', ') : String(value));

function optionsInput(setting: CatalogSetting, label: string, hideLabel: boolean | undefined, value: string, error: string | undefined, onChange: (valor: string) => void) {
  const options = setting.opcoes ?? [];
  if (options.length > OPTIONS_AS_SEGMENTS_MAX) {
    return <SelectInput label={label} hideLabel={hideLabel} value={value} options={options} error={error} onChange={onChange} />;
  }
  const all = options.includes(value) ? options : [value, ...options];
  return <SegmentedField label={label} hideLabel={hideLabel} options={all.map((item) => ({ value: item, label: item }))} value={value} error={error} onChange={onChange} />;
}

/** O campo de uma chave, escolhido pelo tipo; a ajuda fica a cargo de quem o usa. */
export function SettingInput({ setting, hideLabel, value, error, onChange }: {
  setting: CatalogSetting;
  hideLabel?: boolean;
  value: CatalogValue;
  error?: string;
  onChange: (valor: CatalogValue) => void;
}) {
  const label = setting.rotulo;
  const alert = error ? <p role="alert" className={styles.error}>{error}</p> : null;
  if (setting.catalogo === false) {
    return <BlockInput label={label} hideLabel={hideLabel} value={textOf(value)} error={error} onChange={onChange} />;
  }
  switch (setting.tipo) {
    case 'numero':
      return <NumberField label={label} hideLabel={hideLabel} value={typeof value === 'number' ? value : null} step={1} min={0} error={error} onChange={(next) => onChange(next ?? '')} />;
    case 'booleano':
      return (
        <div className={styles.field}>
          <Switch label={value === true ? 'Ligado' : 'Desligado'} aria-label={label} checked={value === true} onCheckedChange={onChange} />
          {alert}
        </div>
      );
    case 'lista':
      return <TagField label={label} hideLabel={hideLabel} value={Array.isArray(value) ? value : []} error={error} onChange={onChange} />;
    case 'opcoes':
      return optionsInput(setting, label, hideLabel, textOf(value), error, onChange);
    case 'bloco':
      return <BlockInput label={label} hideLabel={hideLabel} value={textOf(value)} error={error} onChange={onChange} />;
    case 'cor':
      return <ColorInput label={label} hideLabel={hideLabel} value={textOf(value)} error={error} allowEmpty onChange={onChange} />;
    case 'caminho':
      return <PathInput label={label} hideLabel={hideLabel} value={textOf(value)} spec={setting.caminho ?? { base: 'harness', alvo: 'pasta' }} error={error} onChange={onChange} />;
    case 'yaml':
      return (
        <div className={styles.field} aria-invalid={error ? true : undefined}>
          <CompositeInput setting={setting} hideLabel={hideLabel} value={textOf(value)} onChange={onChange} />
          {alert}
        </div>
      );
    default:
      return <TextInput label={label} hideLabel={hideLabel} value={textOf(value)} error={error} onChange={onChange} />;
  }
}
