import { cleanup, render, screen, within } from '@testing-library/preact';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { Board } from './board';
import { BOARD_SECTIONS } from '../../shared/status';

const task = (id: string, status: string, over: object = {}) => ({ id, title: `Título ${id}`, status, wave: '1', profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', last_outcome: null, spec: 'SPEC-001', ...over });

afterEach(() => { cleanup(); localStorage.clear(); });
beforeEach(() => {
  localStorage.setItem('vostok.quadro.raias', JSON.stringify(BOARD_SECTIONS.map((section) => section.id)));
  localStorage.setItem('vostok.quadro.sentido', 'fluxo');
});

describe('Board com tarefas canceladas', () => {
  it('mostra a cancelada na raia Canceladas com o tom de perigo', () => {
    const { container } = render(<Board tasks={[task('TASK-01', 'done'), task('TASK-02', 'cancelled')]} />);
    expect(within(screen.getByRole('region', { name: 'Canceladas' })).getByText('Título TASK-02')).toBeTruthy();
    expect(container.querySelector('section[data-column="cancelled"] header [data-tone]')?.getAttribute('data-tone')).toBe('danger');
  });

  it('a dependência cancelada não segura a tarefa', () => {
    render(<Board tasks={[task('TASK-02', 'cancelled'), task('TASK-03', 'approved', { depends_on: '[TASK-02]' })]} />);
    expect(within(screen.getByRole('region', { name: 'Prontas para execução' })).getByText('Título TASK-03')).toBeTruthy();
    expect(screen.queryByText('Depende de TASK-02')).toBeNull();
  });

  it('mostra o rótulo cancelada agrupado por onda', () => {
    render(<Board group="onda" tasks={[task('TASK-02', 'cancelled')]} />);
    expect(screen.getByText('cancelada')).toBeTruthy();
  });

  it('põe as canceladas no bloco Concluídas', () => {
    render(<Board view="blocos" tasks={[task('TASK-01', 'done'), task('TASK-02', 'cancelled')]} />);
    expect(screen.getByRole('region', { name: 'Canceladas' })).toBeTruthy();
  });
});
