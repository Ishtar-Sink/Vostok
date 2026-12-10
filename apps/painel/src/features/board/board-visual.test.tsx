import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { Board } from './board';

const task = (id: string, status: string, over: object = {}) => ({ id, title: `Título ${id}`, status, wave: '1', profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', last_outcome: null, spec: 'SPEC-001', ...over });

afterEach(() => { cleanup(); localStorage.clear(); });

describe('Visual do quadro', () => {
  beforeEach(() => localStorage.clear());
  const t = task;

  it('o título da coluna tem ícone e contagem', () => {
    const { container } = render(<Board tasks={[t('TASK-03', 'in_progress'), t('TASK-04', 'in_progress')]} />);
    const header = container.querySelector('section[data-column="running"] header') as HTMLElement;
    expect(header.querySelector('svg')).toBeTruthy();
    expect(header.textContent).toBe('Em execução2');
  });

  it('o cartão tem o chip Tarefa, o ID, o anel e a spec', () => {
    render(<Board showSpec tasks={[t('TASK-03', 'in_progress')]} />);
    const card = screen.getByRole('link', { name: /Título TASK-03/ });
    expect(within(card).getByText('Tarefa')).toBeTruthy();
    expect(within(card).getByText('TASK-03')).toBeTruthy();
    expect(within(card).getByTitle('0 de 1 concluídas')).toBeTruthy();
    expect(within(card).getByText('em SPEC-001')).toBeTruthy();
  });

  it('o quadro diz que só lê', () => {
    render(<Board tasks={[]} />);
    expect(screen.getByText('O quadro só lê: o status é da CLI, por isso não há arrastar.')).toBeTruthy();
  });
});
