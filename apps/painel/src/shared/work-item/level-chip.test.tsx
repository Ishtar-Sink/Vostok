import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { LevelChip, LevelTag, taskLevel } from './level-chip';

afterEach(cleanup);

describe('LevelChip', () => {
  it('mostra a palavra de cada nível', () => {
    const labels = { repo: 'Repositório', project: 'Projeto', spec: 'Spec', story: 'História', task: 'Tarefa' } as const;
    for (const [level, label] of Object.entries(labels)) {
      render(<LevelChip level={level as keyof typeof labels} />);
      expect(screen.getByText(label)).toBeTruthy();
      cleanup();
    }
  });

  it('LevelTag mostra a palavra do nível', () => {
    render(<LevelTag level="spec" />);
    expect(screen.getByText('Spec')).toBeTruthy();
  });

  it('taskLevel devolve story para historia e task no resto', () => {
    expect(taskLevel('historia')).toBe('story');
    expect(taskLevel('tarefa')).toBe('task');
    expect(taskLevel('')).toBe('task');
  });

  it('o ícone fica escondido dos leitores de tela', () => {
    const { container } = render(<LevelChip level="project" />);
    expect(container.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true');
  });
});
