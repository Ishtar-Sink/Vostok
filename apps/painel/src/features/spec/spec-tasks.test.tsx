import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import type { TaskSummary } from '../../shared/api';
import { NO_TASKS, SpecTasks } from './spec-tasks';

const task = (id: string, status: string, wave: string): TaskSummary => ({ id, title: `Título ${id}`, status, wave, profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '' });

const TASKS = [task('TASK-01', 'done', '1'), task('TASK-02', 'done', '1'), task('TASK-03', 'cancelled', '2'), task('TASK-04', 'done', '2'), task('TASK-05', 'in_progress', '3'), task('TASK-06', 'pending', '3')];

afterEach(() => {
  cleanup();
  history.replaceState(null, '', '/');
});

describe('SpecTasks', () => {
  it('a onda concluída e a com cancelada começam recolhidas e a em andamento aberta', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    expect(screen.getByRole('button', { name: 'Onda 1 · 2 de 2 concluídas' }).getAttribute('aria-expanded')).toBe('false');
    expect(screen.getByRole('button', { name: 'Onda 2 · 2 de 2 concluídas' }).getAttribute('aria-expanded')).toBe('false');
    expect(screen.getByRole('button', { name: 'Onda 3 · 0 de 2 concluídas' }).getAttribute('aria-expanded')).toBe('true');
    expect(screen.queryByRole('table', { name: 'Tarefas: Onda 1' })).toBeNull();
    expect(screen.getByRole('table', { name: 'Tarefas: Onda 3' })).toBeTruthy();
  });

  it('o clique no cabeçalho alterna a onda', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    fireEvent.click(screen.getByRole('button', { name: /^Onda 1 / }));
    expect(screen.getByRole('table', { name: 'Tarefas: Onda 1' }).textContent).toContain('TASK-02');
    fireEvent.click(screen.getByRole('button', { name: /^Onda 1 / }));
    expect(screen.queryByRole('table', { name: 'Tarefas: Onda 1' })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: /^Onda 3 / }));
    expect(screen.queryByRole('table', { name: 'Tarefas: Onda 3' })).toBeNull();
  });

  it('as colunas são as do Trabalho', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    const table = screen.getByRole('table', { name: 'Tarefas: Onda 3' });
    expect(within(table).getAllByRole('columnheader').map((header) => header.textContent)).toEqual(['Item', 'Status', 'Progresso', 'Pendência']);
    expect(within(table).getAllByText('1 em execução')).toHaveLength(1);
  });

  it('a linha leva à página da tarefa', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    fireEvent.click(screen.getByText('Título TASK-05'));
    expect(window.location.pathname).toBe('/tarefas/SPEC-001/TASK-05');
  });

  it('spec sem tarefas mostra o aviso', () => {
    render(<SpecTasks spec="SPEC-001" tasks={[]} />);
    expect(screen.getByText('Sem tarefas. Criadas na aprovação do plano.')).toBeTruthy();
    expect(NO_TASKS).toBe('Sem tarefas. Criadas na aprovação do plano.');
    expect(screen.queryByRole('table')).toBeNull();
  });

  it('na spec arquivada cada tarefa leva o selo Arquivada', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} archived />);
    expect(within(screen.getByRole('table', { name: 'Tarefas: Onda 3' })).getAllByText('Arquivada')).toHaveLength(2);
    cleanup();
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    expect(screen.queryByText('Arquivada')).toBeNull();
  });
});
