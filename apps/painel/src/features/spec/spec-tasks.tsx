import { useState } from 'react';
import type { TaskSummary } from '../../shared/api';
import type { StorySummary } from '../../shared/story-api';
import card from '../../shared/item-page/item-page.module.css';
import { DataTable, type Column, type RowGroups } from '../../ui/data-table/data-table';
import { onLinkClick } from '../../shared/router';
import { ChevronDownIcon, ChevronRightIcon } from '../../ui/icons';
import { ActionText, ItemCell, WorkTable } from '../work/work-frame';
import { SubtaskProgress } from '../task/subtasks/subtask-progress';
import { taskRow, type WorkRow } from '../work/work-rows';
import { ACTION_COLUMN, STATUS_COLUMN } from '../work/work-views';
import { storyGroups, type TaskGroup } from './spec-story-groups';
import { StoryGroupHeader } from './spec-story-header';
import { closedText, taskWaves } from './spec-waves';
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

/** O cabeçalho do grupo, que recolhe e expande as tarefas dele. */
function GroupToggle({ group, open, onToggle }: { group: TaskGroup; open: boolean; onToggle: () => void }) {
  const className = group.story ? `${styles.waveToggle} ${styles.storyToggle}` : styles.waveToggle;
  return (
    <Button variant="ghost" className={className} aria-expanded={open} aria-label={`${group.label} · ${closedText(group)}`} onClick={onToggle}>
      {open ? <ChevronDownIcon /> : <ChevronRightIcon />}
      {group.story ? <StoryGroupHeader story={group.story} /> : <span>{group.label}</span>}
      <span className={styles.waveCount}>{closedText(group)}</span>
    </Button>
  );
}

interface SpecTasksProps {
  spec: string;
  tasks: TaskSummary[];
  archived?: boolean;
  stories?: StorySummary[];
}

/** Aba Tarefas: uma tabela só, em que cada história, ou cada onda na spec sem histórias, é uma linha de cabeçalho que recolhe e expande as tarefas dela. */
export function SpecTasks({ spec, tasks, archived = false, stories = [] }: SpecTasksProps) {
  const [flipped, setFlipped] = useState<Set<string>>(new Set());
  if (tasks.length === 0) return <p className={card.muted}>{NO_TASKS}</p>;
  const groups: TaskGroup[] = stories.length > 0 ? storyGroups(tasks, stories) : taskWaves(tasks);
  const byKey = new Map(groups.map((group) => [group.key, group]));
  const groupOf = new Map(groups.flatMap((group) => group.tasks.map((task) => [task.id, group.key])));
  const isOpen = (key: string) => flipped.has(key) === (byKey.get(key)?.startsCollapsed ?? false);
  const toggle = (key: string) => {
    setFlipped((current) => {
      const next = new Set(current);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  };
  const rowGroups: RowGroups<WorkRow> = {
    of: (row) => groupOf.get(row.id) ?? '',
    isOpen,
    header: (key) => {
      const group = byKey.get(key);
      return group ? <GroupToggle group={group} open={isOpen(key)} onToggle={() => toggle(key)} /> : null;
    },
  };
  const rows = groups.flatMap((group) => group.tasks.map((task) => ({ ...taskRow(spec, task, 0, archived), detail: task.persona ? [task.persona] : [] })));
  return (
    <div className={styles.tasksTab}>
      <WorkTable tight>
        <DataTable caption="Tarefas da spec" rows={rows} rowKey={(row) => row.key} rowHref={(row) => row.href} columns={COLUMNS} groups={rowGroups} />
      </WorkTable>
    </div>
  );
}
