import { useState } from 'react';
import type { AllSettings, CatalogSetting } from '../../../shared/api';
import { DataTable } from '../../../ui/data-table/data-table';
import { filterKeys, groupsOf, useLocalValues, valueOf } from './pilot-data';
import { PilotField } from './pilot-field';
import styles from './pilots.module.css';

export function PilotTable({ data }: { data: AllSettings }) {
  const groups = groupsOf(data);
  const [group, setGroup] = useState<string | null>(null);
  const [structural, setStructural] = useState(false);
  const [skill, setSkill] = useState(false);
  const [query, setQuery] = useState('');
  const [local, setLocal] = useLocalValues();
  const rows = filterKeys(data.chaves, { group, structural, skill, query });
  const anchor = groups.find((item) => item.name === group)?.anchor;
  return (
    <div className={styles.stack}>
      <div className={styles.filters}>
        <div className={styles.control}>
          <label htmlFor="piloto-filtro-grupo" className={styles.label}>Grupo</label>
          <select id="piloto-filtro-grupo" className={styles.input} value={group ?? ''} onChange={(event) => setGroup(event.currentTarget.value || null)}>
            <option value="">Todos</option>
            {groups.map((item) => <option key={item.name} value={item.name}>{item.name}</option>)}
          </select>
        </div>
        <div className={styles.control}>
          <label htmlFor="piloto-filtro-nome" className={styles.label}>Filtrar por nome</label>
          <input id="piloto-filtro-nome" type="search" className={styles.input} value={query} onInput={(event) => setQuery(event.currentTarget.value)} />
        </div>
        <label className={styles.check}>
          <input type="checkbox" checked={structural} onChange={(event) => setStructural(event.currentTarget.checked)} />
          Só estruturais
        </label>
        <label className={styles.check}>
          <input type="checkbox" checked={skill} onChange={(event) => setSkill(event.currentTarget.checked)} />
          Só com pedido ao chat
        </label>
      </div>
      <div id={anchor}>
        <DataTable<CatalogSetting>
          caption="Todas as configurações"
          rows={rows}
          rowKey={(row) => row.chave}
          columns={[
            { id: 'grupo', header: 'Grupo', cell: (row) => row.grupo, width: '14%' },
            { id: 'configuracao', header: 'Configuração', primary: true, width: '30%', cell: (row) => (<><strong>{row.rotulo}</strong><br /><code className={styles.key}>{row.chave}</code></>) },
            { id: 'valor', header: 'Valor', cell: (row) => <PilotField compact setting={row} value={valueOf(row, local)} onChange={(valor) => setLocal(row.chave, valor)} /> },
          ]}
        />
      </div>
    </div>
  );
}
