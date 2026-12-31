import { useState } from 'react';
import type { TaskSummary } from '../../shared/api';
import card from '../../shared/item-page/item-page.module.css';
import { DataTable, type Column, type RowGroups } from '../../ui/data-table/data-table';
import { onLinkClick } from '../../shared/router';
import { ChevronDownIcon, ChevronRightIcon } from '../../ui/icons';
import { ActionText, ItemCell, WorkTable } from '../work/work-frame';
import { SubtaskProgress } from '../task/subtasks/subtask-progress';
import { taskRow, type WorkRow } from '../work/work-rows';
import { ACTION_COLUMN, STATUS_COLUMN } from '../work/work-views';
import { closedText, NO_WAVE_KEY, taskWaves } from './spec-waves';
import { Button } from '../../ui/button/button';
import styles from './spec-tasks.module.css';

export const NO_TASKS = 'Sem tarefas. Criadas na aprovação do plano.';

/** A onda da tarefa, escrita como "onda 3" (sem onda, um traço), e abaixo o progresso das subtarefas, quando há. */
function WaveCell({ row }: { row: WorkRow }) {
  const wave = <span className={styles.waveText}>{row.wave ? `onda ${row.wave}` : '—'}</span>;
  if (!row.subtasks) return wave;
  return (
    <span className={styles.waveProgress}>
      {wave}
      <SubtaskProgress count={row.subtasks} blocked={row.status === 'blocked'} />
    </span>
  );
}

const WAVE_COLUMN: Column<WorkRow> = {
  id: 'progress',
  header: 'Progresso',
  width: '92px',
  cell: (row) => <WaveCell row={row} />,
};

/** Pendência da tarefa: o texto e a cor de `row.action`, com o tamanho do estudo; sem ação, um traço. */
const ACTION: Column<WorkRow> = {
  ...ACTION_COLUMN,
  width: '172px',
  cell: (row) => (row.action ? <span className={row.action.kind === 'none' ? `${styles.need} ${styles.noAction}` : styles.need}><ActionText action={row.action} place="table" /></span> : '—'),
};

/** Seta da última coluna: só o ícone, com o nome "Abrir TASK-NN"; o cabeçalho é só para leitor de tela. */
const GO_COLUMN: Column<WorkRow> = {
  id: 'open',
  header: 'Abrir',
  hideHeader: true,
  width: '110px',
  cell: (row) => (
    <a href={row.href} onClick={onLinkClick} className={styles.go} aria-label={`Abrir ${row.id}`} title={`Abrir ${row.id}`}>
      <ChevronRightIcon />
    </a>
  ),
};

const COLUMNS: Column<WorkRow>[] = [{ id: 'item', header: 'Tarefa', primary: true, cell: (row) => <ItemCell row={row} /> }, { ...STATUS_COLUMN, width: '216px' }, WAVE_COLUMN, ACTION, GO_COLUMN];

/** Aba Tarefas: uma tabela só, em que cada onda é uma linha de cabeçalho que recolhe e expande as tarefas dela. */
export function SpecTasks({ spec, tasks, archived = false }: { spec: string; tasks: TaskSummary[]; archived?: boolean }) {
  const [flipped, setFlipped] = useState<Set<string>>(new Set());
  if (tasks.length === 0) return <p className={card.muted}>{NO_TASKS}</p>;
  const waves = taskWaves(tasks);
  const byKey = new Map(waves.map((wave) => [wave.key, wave]));
  const isOpen = (key: string) => {
    const wave = byKey.get(key);
    return wave === undefined ? true : flipped.has(key) === wave.startsCollapsed;
  };
  const toggle = (key: string) => {
    setFlipped((current) => {
      const next = new Set(current);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  };
  const groups: RowGroups<WorkRow> = {
    of: (row) => row.wave || NO_WAVE_KEY,
    isOpen,
    header: (key) => {
      const wave = byKey.get(key);
      if (wave === undefined) return null;
      return (
        <Button variant="ghost" className={styles.waveToggle} aria-expanded={isOpen(key)} aria-label={`${wave.label} · ${closedText(wave)}`} onClick={() => toggle(key)}>
          {isOpen(key) ? <ChevronDownIcon /> : <ChevronRightIcon />}
          <span>{wave.label}</span>
          <span className={styles.waveCount}>{closedText(wave)}</span>
        </Button>
      );
    },
  };
  const rows = waves.flatMap((wave) => wave.tasks.map((task) => ({ ...taskRow(spec, task, 0, archived), detail: task.persona ? [task.persona] : [] })));
  return (
    <div className={styles.tasksTab}>
      <WorkTable tight>
        <DataTable caption="Tarefas da spec" rows={rows} rowKey={(row) => row.key} rowHref={(row) => row.href} columns={COLUMNS} groups={groups} />
      </WorkTable>
    </div>
  );
}
