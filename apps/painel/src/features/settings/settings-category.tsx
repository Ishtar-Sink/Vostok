import type { CatalogValue } from '../../shared/api';
import { Badge } from '../../ui/badge/badge';
import { Button } from '../../ui/button/button';
import { Callout } from '../../ui/callout/callout';
import { Card } from '../../ui/card/card';
import { ChevronDownIcon } from '../../ui/icons';
import { shownValue, type Draft } from './settings-draft';
import type { SettingsGroupView } from './settings-fields';
import { SettingField } from './setting-field';
import styles from './settings-category.module.css';

export const PANEL_PORT_KEY = 'main.panel_port';
export function panelNote(address: string): string {
  return `Vale na próxima vez que o painel abrir. Agora ele está em ${address}.`;
}

const NOTHING_DAILY = 'Nada aqui é do dia a dia. São os nomes que o harness lê nos arquivos: trocar um valor não converte o que já existe. Tudo fica no Avançado.';

/** O painel da categoria: as essenciais à vista e o Avançado recolhido no pé, em subgrupos quando aberto. */
export function SettingsCategory({ group, values, errors, changed, highlighted, advancedOpen, panelAddress, onToggleAdvanced, onChange, onUndo }: {
  group: SettingsGroupView;
  values: Draft;
  errors: Record<string, string>;
  changed: Set<string>;
  highlighted: string | null;
  advancedOpen: boolean;
  panelAddress: string;
  onToggleAdvanced: (categoria: string) => void;
  onChange: (chave: string, valor: CatalogValue) => void;
  onUndo: (chave: string) => void;
}) {
  const advancedId = `avancado-${group.anchor}`;
  const field = (key: SettingsGroupView['keys'][number]) => (
    <SettingField
      key={key.chave}
      setting={key}
      value={shownValue(key, values)}
      error={errors[key.chave]}
      changed={changed.has(key.chave)}
      highlighted={highlighted === key.chave}
      note={key.chave === PANEL_PORT_KEY ? panelNote(panelAddress) : undefined}
      onChange={(valor) => onChange(key.chave, valor)}
      onUndo={onUndo}
    />
  );
  return (
    <Card
      as="section"
      id={group.anchor}
      aria-labelledby={`grupo-${group.anchor}`}
      className={styles.panel}
    >
      <header className={styles.header}>
        <h2 id={`grupo-${group.anchor}`} className={styles.title}>{group.name}</h2>
        <p className={styles.summary}>{group.summary}</p>
      </header>
      {group.essential.length > 0 ? group.essential.map(field) : <Callout tone="info" className={styles.note}>{NOTHING_DAILY}</Callout>}
      {group.advancedCount > 0 ? (
        <div className={styles.advanced}>
          <Button
            variant="ghost"
            block
            aria-expanded={advancedOpen}
            aria-controls={advancedId}
            className={styles.advancedToggle}
            onClick={() => onToggleAdvanced(group.name)}
          >
            <span className={styles.advancedTitle}>Avançado</span>
            <Badge tone="neutral" className={styles.advancedCount}>{group.advancedCount}</Badge>
            <span className={styles.advancedHint}>{group.advanced.map((item) => item.subgroup).join(' · ')}</span>
            <ChevronDownIcon className={styles.advancedIcon} />
          </Button>
          <div id={advancedId}>
            {advancedOpen
              ? group.advanced.map((item) => (
                  <div key={item.subgroup}>
                    <h3 className={styles.subgroup}>{item.subgroup}</h3>
                    {item.keys.map(field)}
                  </div>
                ))
              : null}
          </div>
        </div>
      ) : null}
    </Card>
  );
}
