import type { AllSettings, CatalogValue } from '../../shared/api';
import { COMPACT_QUERY } from '../../ui/app-shell/app-shell.constants';
import { useMediaQuery } from '../../ui/app-shell/use-media-query';
import type { Draft } from './settings-draft';
import { groupsOf } from './settings-fields';
import { categoryMarks } from './settings-marks';
import { SettingsCategory } from './settings-category';
import { SettingsNav } from './settings-nav';
import { SettingsResults } from './settings-results';
import type { SearchResult } from './settings-search';
import styles from './settings-page.module.css';

/** A categoria aberta (ou os resultados da busca) e a lista das categorias: à direita em tela larga, em pílulas no topo em tela compacta. */
export function SettingsLayout({ data, values, errors, changed, group, highlighted, advancedOpen, panelAddress, search, query, onGroupChange, onToggleAdvanced, onChange, onUndo, onOpenResult, onClearSearch }: {
  data: AllSettings;
  values: Draft;
  errors: Record<string, string>;
  changed: Set<string>;
  group: string;
  highlighted: string | null;
  advancedOpen: Set<string>;
  panelAddress: string;
  search: SearchResult | null;
  query: string;
  onGroupChange: (categoria: string) => void;
  onToggleAdvanced: (categoria: string) => void;
  onChange: (chave: string, valor: CatalogValue) => void;
  onUndo: (chave: string) => void;
  onOpenResult: (categoria: string, chave: string | null) => void;
  onClearSearch: () => void;
}) {
  const compact = useMediaQuery(COMPACT_QUERY);
  const groups = groupsOf(data);
  const current = groups.find((item) => item.name === group) ?? groups[0];
  if (!current) return null;
  const scrollToResult = (categoria: string) => {
    const anchor = groups.find((item) => item.name === categoria)?.anchor;
    document.getElementById(`resultado-${anchor}`)?.scrollIntoView({ block: 'start' });
  };
  const content = search ? (
    <SettingsResults
      result={search}
      query={query}
      values={values}
      errors={errors}
      changed={changed}
      highlighted={highlighted}
      panelAddress={panelAddress}
      onOpen={onOpenResult}
      onClear={onClearSearch}
      onChange={onChange}
      onUndo={onUndo}
    />
  ) : (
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
  );
  const list = (
    <SettingsNav
      groups={groups}
      current={current.name}
      marks={categoryMarks(data, [...changed], Object.keys(errors))}
      counts={search?.counts}
      variant={compact ? 'pills' : 'list'}
      onSelect={search ? scrollToResult : onGroupChange}
    />
  );
  return (
    <div className={styles.layout}>
      {compact ? list : null}
      {content}
      {compact ? null : list}
    </div>
  );
}
