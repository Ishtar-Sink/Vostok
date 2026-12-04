import type { AllSettings, CatalogValue } from '../../shared/api';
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
      <nav aria-label="Grupos de configuração" className={styles.groupList}>
        {groups.map((item) => (
          <button key={item.name} type="button" aria-current={item.name === current.name ? 'true' : undefined} onClick={() => onGroupChange(item.name)}>
            <span>{item.name}</span>
            <span className={styles.count}>{item.keys.length}</span>
          </button>
        ))}
      </nav>
      <div className={styles.groupPick}>
        <label htmlFor="grupo-atual" className={styles.label}>Grupo</label>
        <select id="grupo-atual" className={styles.input} value={current.name} onChange={(event) => onGroupChange(event.currentTarget.value)}>
          {groups.map((item) => <option key={item.name} value={item.name}>{item.name}</option>)}
        </select>
      </div>
      <section id={current.anchor} className={styles.group} data-destaque={highlighted === current.anchor ? 'true' : undefined}>
        <h2>{current.name}</h2>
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
      </section>
    </div>
  );
}
