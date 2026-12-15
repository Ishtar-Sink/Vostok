import { describe, expect, it } from 'vitest';
import type { TaskSummary } from '../../shared/api';
import { closedText, taskWaves } from './spec-waves';

const task = (id: string, status: string, wave: string): TaskSummary => ({ id, title: `Título ${id}`, status, wave, profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '' });

describe('taskWaves', () => {
  it('agrupa por onda em ordem numérica e deixa a sem onda por último', () => {
    const tasks = [task('TASK-01', 'done', '2'), task('TASK-02', 'done', '10'), task('TASK-03', 'pending', ''), task('TASK-04', 'pending', '1')];
    expect(taskWaves(tasks).map((wave) => wave.label)).toEqual(['Onda 1', 'Onda 2', 'Onda 10', 'Sem onda']);
    expect(taskWaves(tasks)[0].tasks.map((item) => item.id)).toEqual(['TASK-04']);
  });

  it('conta as canceladas como concluídas', () => {
    const tasks = [task('TASK-01', 'done', '1'), task('TASK-02', 'cancelled', '1'), task('TASK-03', 'in_progress', '1')];
    expect(closedText(taskWaves(tasks)[0])).toBe('2 de 3 concluídas');
    expect(taskWaves(tasks)[0].startsCollapsed).toBe(false);
  });

  it('a onda só com concluídas e canceladas começa recolhida', () => {
    const tasks = [task('TASK-01', 'done', '1'), task('TASK-02', 'cancelled', '1'), task('TASK-03', 'done', '2')];
    expect(taskWaves(tasks).map((wave) => [wave.label, wave.startsCollapsed, closedText(wave)])).toEqual([
      ['Onda 1', true, '2 de 2 concluídas'],
      ['Onda 2', true, '1 de 1 concluídas'],
    ]);
  });
});
