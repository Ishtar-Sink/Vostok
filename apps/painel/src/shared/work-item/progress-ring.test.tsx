import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { ProgressRing } from './progress-ring';

afterEach(cleanup);

describe('ProgressRing', () => {
  it('o title diz X de Y concluídas', () => {
    const { container } = render(<ProgressRing done={1} total={3} />);
    const root = container.firstElementChild as HTMLElement;
    expect(root.getAttribute('title')).toBe('1 de 3 concluídas');
    expect(root.getAttribute('data-state')).toBe('progress');
    expect(container.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true');
    expect(screen.getByText('1 de 3 concluídas')).toBeTruthy();
  });

  it('completo tem data-state done e o anel cheio', () => {
    const { container } = render(<ProgressRing done={2} total={2} />);
    expect(container.firstElementChild?.getAttribute('data-state')).toBe('done');
    const value = container.querySelectorAll('circle')[1];
    expect(Number(value.getAttribute('stroke-dashoffset'))).toBeCloseTo(0);
  });

  it('bloqueado tem data-state blocked', () => {
    const { container } = render(<ProgressRing done={0} total={1} blocked />);
    expect(container.firstElementChild?.getAttribute('data-state')).toBe('blocked');
  });

  it('sem total mostra o travessão', () => {
    const { container } = render(<ProgressRing done={0} total={0} />);
    expect(container.querySelector('svg')).toBeNull();
    expect(container.textContent).toBe('—');
    expect(container.firstElementChild?.getAttribute('title')).toBe('0 de 0 concluídas');
  });
});
