import type { CatalogValue } from '../../shared/api';
import { Button } from '../../ui/button/button';
import { Card } from '../../ui/card/card';
import { EmptyState } from '../../ui/empty-state/empty-state';
import { SearchIcon } from '../../ui/icons';
import { Marked } from './search-mark';
import { SettingField } from './setting-field';
import { shownValue, type Draft } from './settings-draft';
import type { SettingsGroupView } from './settings-fields';
import { PANEL_PORT_KEY, panelNote } from './settings-category';
import type { SearchResult } from './settings-search';
import styles from './settings-results.module.css';
import touch from './settings-touch.module.css';

interface Props {
  result: SearchResult;
  query: string;
  values: Draft;
  errors: Record<string, string>;
  changed: Set<string>;
  highlighted: string | null;
  panelAddress: string;
  onOpen: (categoria: string, chave: string | null) => void;
  onClear: () => void;
  onChange: (chave: string, valor: CatalogValue) => void;
  onUndo: (chave: string) => void;
}

function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

/** Os resultados da busca no lugar do painel da categoria: um cartão por categoria, com os campos editáveis. */
export function SettingsResults({ result, query, values, errors, changed, highlighted, panelAddress, onOpen, onClear, onChange, onUndo }: Props) {
  const term = query.trim();
  if (result.total === 0) {
    return (
      <Card as="section" className={styles.empty}>
        <SearchIcon size={24} className={styles.icon} />
        <EmptyState
          className={styles.emptyState}
          title={`Nenhuma configuração com “${term}”`}
          description="A busca olha o nome, a chave (como main.panel_port) e a descrição de todas as configurações, inclusive as do Avançado."
          action={<Button onClick={onClear}>Limpar a busca</Button>}
        />
      </Card>
    );
  }
  const field = (key: SettingsGroupView['keys'][number]) => (
    <SettingField
      key={key.chave}
      setting={key}
      value={shownValue(key, values)}
      error={errors[key.chave]}
      changed={changed.has(key.chave)}
      highlighted={highlighted === key.chave}
      note={key.chave === PANEL_PORT_KEY ? panelNote(panelAddress) : undefined}
      terms={result.terms}
      onChange={(valor) => onChange(key.chave, valor)}
      onUndo={onUndo}
    />
  );
  return (
    <div className={styles.results}>
      <p aria-live="polite" className={styles.count}>
        <strong>{plural(result.total, 'configuração', 'configurações')}</strong> com “{term}” em {plural(result.groups.length, 'categoria', 'categorias')}. Os campos já podem ser editados aqui.
      </p>
      {result.groups.map((group) => (
        <Card key={group.name} as="section" id={`resultado-${group.anchor}`} aria-labelledby={`resultado-titulo-${group.anchor}`} className={styles.group}>
          <header className={`${styles.header} ${touch.touch}`}>
            <h2 id={`resultado-titulo-${group.anchor}`} className={styles.title}>
              <Marked text={group.name} terms={result.terms} />
            </h2>
            <Button variant="ghost" onClick={() => onOpen(group.name, group.essential.length > 0 ? null : (group.advanced[0]?.keys[0]?.chave ?? null))}>
              Abrir a categoria
            </Button>
          </header>
          {group.essential.map(field)}
          {group.advanced.map((item) => (
            <div key={item.subgroup}>
              <h3 className={styles.subgroup}>Avançado › <Marked text={item.subgroup} terms={result.terms} /></h3>
              {item.keys.map(field)}
            </div>
          ))}
        </Card>
      ))}
    </div>
  );
}
