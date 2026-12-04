import type { AllSettings, CatalogValue } from '../../shared/api';
import page from '../../shared/page.module.css';
import { Card } from '../../ui/card/card';
import { SelectInput } from './fields/select-input';
import { SettingField } from './setting-field';
import { shownValue, type Draft } from './settings-draft';
import { groupsOf } from './settings-fields';
import styles from './settings-page.module.css';

export function SettingsLayout({ data, values, errors, group, highlighted, onGroupChange, onChange }: {
  data: AllSettings;
  values: Draft;
  errors: Record<string, string>;
  group: string;
  highlighted: string | null;
  onGroupChange: (grupo: string) => void;
  onChange: (chave: string, valor: CatalogValue) => void;
}) {
  const groups = groupsOf(data);
  const current = groups.find((item) => item.name === group) ?? groups[0];
  if (!current) return null;
  return (
    <div className={styles.split}>
      <div className={styles.groupColumn}>
        <p className={page.asideTitle} aria-hidden="true">Grupos</p>
        <nav aria-label="Grupos de configuração" className={styles.groupList}>
          {groups.map((item) => (
            <button key={item.name} type="button" aria-current={item.name === current.name ? 'true' : undefined} onClick={() => onGroupChange(item.name)}>
              {item.name}
            </button>
          ))}
        </nav>
      </div>
      <div className={styles.groupPick}>
        <SelectInput label="Grupo" value={current.name} options={groups.map((item) => item.name)} onChange={onGroupChange} />
      </div>
      <Card
        as="section"
        id={current.anchor}
        aria-labelledby={`grupo-${current.anchor}`}
        className={styles.group}
        data-destaque={highlighted === current.anchor ? 'true' : undefined}
      >
        <h2 id={`grupo-${current.anchor}`}>{current.name}</h2>
        <p className={styles.help}><code>{current.file}</code></p>
        {current.keys.map((key) => (
          <SettingField
            key={key.chave}
            setting={key}
            value={shownValue(key, values)}
            error={errors[key.chave]}
            highlighted={highlighted === key.chave}
            onChange={(valor) => onChange(key.chave, valor)}
          />
        ))}
      </Card>
    </div>
  );
}
