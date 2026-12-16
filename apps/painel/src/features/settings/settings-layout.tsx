import type { AllSettings, CatalogValue } from '../../shared/api';
import type { Draft } from './settings-draft';
import { groupsOf } from './settings-fields';
import { categoryMarks } from './settings-marks';
import { SettingsCategory } from './settings-category';
import { SettingsNav } from './settings-nav';
import styles from './settings-page.module.css';

/** A categoria aberta à esquerda e a lista das categorias à direita, depois do conteúdo no HTML. */
export function SettingsLayout({ data, values, errors, changed, group, highlighted, advancedOpen, panelAddress, onGroupChange, onToggleAdvanced, onChange, onUndo }: {
  data: AllSettings;
  values: Draft;
  errors: Record<string, string>;
  changed: Set<string>;
  group: string;
  highlighted: string | null;
  advancedOpen: Set<string>;
  panelAddress: string;
  onGroupChange: (categoria: string) => void;
  onToggleAdvanced: (categoria: string) => void;
  onChange: (chave: string, valor: CatalogValue) => void;
  onUndo: (chave: string) => void;
}) {
  const groups = groupsOf(data);
  const current = groups.find((item) => item.name === group) ?? groups[0];
  if (!current) return null;
  return (
    <div className={styles.layout}>
      <SettingsCategory
        group={current}
        values={values}
        errors={errors}
        changed={changed}
        highlighted={highlighted}
        advancedOpen={advancedOpen.has(current.name)}
        panelAddress={panelAddress}
        onToggleAdvanced={onToggleAdvanced}
        onChange={onChange}
        onUndo={onUndo}
      />
      <SettingsNav groups={groups} current={current.name} marks={categoryMarks(data, [...changed], Object.keys(errors))} onSelect={onGroupChange} />
    </div>
  );
}
