import type { TaskSummary } from '../../shared/api';
import { isClosedTask } from '../../shared/status';

export interface TaskWave {
  key: string;
  label: string;
  tasks: TaskSummary[];
  closed: number;
  startsCollapsed: boolean;
}

const NO_WAVE_LABEL = 'Sem onda';
export const NO_WAVE_KEY = 'sem-onda';
const waveOrder = (wave: string) => (wave === '' ? Number.POSITIVE_INFINITY : Number(wave));

/** As tarefas da spec por onda, em ordem numérica e com a sem onda no fim; a onda toda concluída ou cancelada começa recolhida. */
export function taskWaves(tasks: TaskSummary[]): TaskWave[] {
  const waves = [...new Set(tasks.map((task) => task.wave))].sort((a, b) => waveOrder(a) - waveOrder(b));
  return waves.map((wave) => {
    const inWave = tasks.filter((task) => task.wave === wave);
    const closed = inWave.filter((task) => isClosedTask(task.status)).length;
    return { key: wave || NO_WAVE_KEY, label: wave ? `Onda ${wave}` : NO_WAVE_LABEL, tasks: inWave, closed, startsCollapsed: closed === inWave.length };
  });
}

/** Contagem do cabeçalho da onda; cancelada conta como concluída (estudo, seção 3.9). */
export const closedText = (wave: TaskWave): string => `${String(wave.closed)} de ${String(wave.tasks.length)} concluídas`;
