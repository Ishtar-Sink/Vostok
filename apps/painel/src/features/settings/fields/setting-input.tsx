import type { CatalogSetting, CatalogValue } from '../../../shared/api';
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

const textOf = (value: CatalogValue) => (Array.isArray(value) ? value.join(', ') : String(value));

/** O campo de uma chave, escolhido pelo tipo; a ajuda fica a cargo de quem o usa. */
export function SettingInput({ setting, value, error, onChange }: {
  setting: CatalogSetting;
  value: CatalogValue;
  error?: string;
  onChange: (valor: CatalogValue) => void;
}) {
  const label = setting.rotulo;
  const alert = error ? <p role="alert" className={styles.error}>{error}</p> : null;
  if (setting.catalogo === false) {
    return <BlockInput label={label} value={textOf(value)} error={error} onChange={onChange} />;
  }
  switch (setting.tipo) {
    case 'numero':
      return <NumberField label={label} value={typeof value === 'number' ? value : null} step={1} min={0} error={error} onChange={(next) => onChange(next ?? '')} />;
    case 'booleano':
      return (
        <div className={styles.field}>
          <Switch label={label} checked={value === true} onCheckedChange={onChange} />
          {alert}
        </div>
      );
    case 'lista':
      return <TagField label={label} value={Array.isArray(value) ? value : []} error={error} onChange={onChange} />;
    case 'opcoes':
      return <SelectInput label={label} value={textOf(value)} options={setting.opcoes ?? []} error={error} onChange={onChange} />;
    case 'bloco':
      return <BlockInput label={label} value={textOf(value)} error={error} onChange={onChange} />;
    case 'cor':
      return <ColorInput label={label} value={textOf(value)} error={error} allowEmpty onChange={onChange} />;
    case 'caminho':
      return <PathInput label={label} value={textOf(value)} spec={setting.caminho ?? { base: 'harness', alvo: 'pasta' }} error={error} onChange={onChange} />;
    case 'yaml':
      return (
        <div className={styles.field} aria-invalid={error ? true : undefined}>
          <CompositeInput setting={setting} value={textOf(value)} onChange={onChange} />
          {alert}
        </div>
      );
    default:
      return <TextInput label={label} value={textOf(value)} error={error} onChange={onChange} />;
  }
}
