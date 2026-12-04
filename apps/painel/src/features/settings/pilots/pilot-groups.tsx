import { useState } from 'react';
import type { AllSettings } from '../../../shared/api';
import { groupsOf, useLocalValues, valueOf } from './pilot-data';
import { PilotField } from './pilot-field';
import styles from './pilots.module.css';

export function PilotGroups({ data }: { data: AllSettings }) {
  const groups = groupsOf(data);
  const [current, setCurrent] = useState(groups[0]?.name ?? '');
  const [local, setLocal] = useLocalValues();
  const group = groups.find((item) => item.name === current) ?? groups[0];
  if (!group) return null;
  return (
    <div className={styles.split}>
      <nav aria-label="Grupos de configuração" className={styles.groupList}>
        {groups.map((item) => (
          <button key={item.name} type="button" aria-current={item.name === group.name ? 'true' : undefined} onClick={() => setCurrent(item.name)}>
            <span>{item.name}</span>
            <span className={styles.count}>{item.keys.length}</span>
          </button>
        ))}
      </nav>
      <div className={styles.groupPick}>
        <label htmlFor="piloto-grupo" className={styles.label}>Grupo</label>
        <select id="piloto-grupo" className={styles.input} value={group.name} onChange={(event) => setCurrent(event.currentTarget.value)}>
          {groups.map((item) => <option key={item.name} value={item.name}>{item.name}</option>)}
        </select>
      </div>
      <section id={group.anchor} className={styles.group}>
        <h2>{group.name}</h2>
        <p className={styles.help}><code>{group.file}</code></p>
        {group.keys.map((key) => (
          <PilotField key={key.chave} setting={key} value={valueOf(key, local)} onChange={(valor) => setLocal(key.chave, valor)} />
        ))}
      </section>
    </div>
  );
}
