import { useState } from 'react';
import type { TaskSummary } from '../../shared/api';
import card from '../../shared/item-page/item-page.module.css';
import { DataTable } from '../../ui/data-table/data-table';
import { ChevronDownIcon, ChevronRightIcon } from '../../ui/icons';
import { ItemCell, WorkTable } from '../work/work-frame';
import { taskRow } from '../work/work-rows';
import { PENDENCY_COLUMN, PROGRESS_COLUMN, STATUS_COLUMN } from '../work/work-views';
import { closedText, taskWaves, type TaskWave } from './spec-waves';
import styles from './spec-tasks.module.css';

export const NO_TASKS = 'Sem tarefas. Criadas na aprovação do plano.';

function WaveTable({ spec, wave, archived }: { spec: string; wave: TaskWave; archived: boolean }) {
  return (
    <WorkTable>
      <DataTable
        caption={`Tarefas: ${wave.label}`}
        rows={wave.tasks.map((task) => taskRow(spec, task, 0, archived))}
        rowKey={(row) => row.key}
        rowHref={(row) => row.href}
        columns={[{ id: 'item', header: 'Item', primary: true, width: '420px', cell: (row) => <ItemCell row={row} /> }, STATUS_COLUMN, PROGRESS_COLUMN, PENDENCY_COLUMN]}
      />
    </WorkTable>
  );
}

/** Aba Tarefas: uma tabela por onda, com o cabeçalho que recolhe e expande a onda. */
export function SpecTasks({ spec, tasks, archived = false }: { spec: string; tasks: TaskSummary[]; archived?: boolean }) {
  const [flipped, setFlipped] = useState<Set<string>>(new Set());
  if (tasks.length === 0) return <p className={card.muted}>{NO_TASKS}</p>;
  const toggle = (key: string) => {
    setFlipped((current) => {
      const next = new Set(current);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  };
  return (
    <div className={styles.waves}>
      {taskWaves(tasks).map((wave) => {
        const open = flipped.has(wave.key) === wave.startsCollapsed;
        const panelId = `onda-${wave.key}`;
        return (
          <section key={wave.key} className={styles.wave} aria-labelledby={`${panelId}-titulo`}>
            <h3 id={`${panelId}-titulo`} className={styles.waveTitle}>
              <button type="button" className={styles.waveToggle} aria-expanded={open} aria-controls={panelId} onClick={() => toggle(wave.key)}>
                {open ? <ChevronDownIcon /> : <ChevronRightIcon />}
                {`${wave.label} · `}
                <span className={styles.waveCount}>{closedText(wave)}</span>
              </button>
            </h3>
            <div id={panelId} hidden={!open}>
              <WaveTable spec={spec} wave={wave} archived={archived} />
            </div>
          </section>
        );
      })}
    </div>
  );
}
