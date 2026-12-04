import { useState } from 'react';
import type { AllSettings } from '../../../shared/api';
import { EmptyState } from '../../../ui/empty-state/empty-state';
import { filterKeys, groupsOf, useLocalValues, valueOf } from './pilot-data';
import { PilotField } from './pilot-field';
import styles from './pilots.module.css';

export function PilotSearch({ data }: { data: AllSettings }) {
  const [query, setQuery] = useState('');
  const [local, setLocal] = useLocalValues();
  const shown = new Set(filterKeys(data.chaves, { group: null, structural: false, skill: false, query }).map((key) => key.chave));
  const groups = groupsOf(data)
    .map((group) => ({ ...group, keys: group.keys.filter((key) => shown.has(key.chave)) }))
    .filter((group) => group.keys.length > 0);
  return (
    <div className={styles.stack}>
      <div className={styles.searchBar}>
        <label htmlFor="piloto-busca" className={styles.label}>Buscar configuração</label>
        <input id="piloto-busca" type="search" className={styles.input} value={query} onInput={(event) => setQuery(event.currentTarget.value)} />
        <p className={styles.help} role="status">{shown.size} de {data.chaves.length} chaves</p>
      </div>
      {groups.length === 0 ? <EmptyState title="Nenhuma configuração encontrada" description="Tente outra palavra na busca." /> : null}
      {groups.map((group) => (
        <details key={group.name} open id={group.anchor} className={styles.fold}>
          <summary>{group.name} <span className={styles.count}>{group.keys.length}</span></summary>
          <div className={styles.foldBody}>
            {group.keys.map((key) => (
              <PilotField key={key.chave} setting={key} value={valueOf(key, local)} onChange={(valor) => setLocal(key.chave, valor)} />
            ))}
          </div>
        </details>
      ))}
    </div>
  );
}
