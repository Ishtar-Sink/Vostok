import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { SegmentedProgress } from './segmented-progress';
import type { ProgressSegment } from './segmented-progress.types';

afterEach(cleanup);

const segments: readonly ProgressSegment[] = [
  { id: 'rec', label: 'Recomendada', value: 6, tone: 'success' },
  { id: 'oth', label: 'Outra', value: 2, tone: 'primary' },
  { id: 'pen', label: 'Pendente', value: 0, tone: 'warning' },
];

function bars(container: HTMLElement) {
  return Array.from(container.querySelectorAll<HTMLElement>('[data-tone]')).filter(
    (el) => el.closest('ul') === null,
  );
}

describe('SegmentedProgress', () => {
  it('role img com aria-label montado dos rótulos e valores', () => {
    render(<SegmentedProgress label="Decisões" segments={segments} />);
    const barra = screen.getByRole('img');
    expect(barra.getAttribute('aria-label')).toBe(
      'Decisões. Recomendada: 6, Outra: 2, Pendente: 0',
    );
  });

  it('a largura de cada segmento é proporcional ao valor', () => {
    const { container } = render(<SegmentedProgress label="Decisões" segments={segments} />);
    const [primeiro, segundo] = bars(container);
    expect(primeiro?.style.flexGrow).toBe('6');
    expect(segundo?.style.flexGrow).toBe('2');
  });

  it('segmento com valor zero não é desenhado mas aparece na legenda', () => {
    const { container } = render(<SegmentedProgress label="Decisões" segments={segments} />);
    expect(bars(container)).toHaveLength(2);
    const itens = screen.getAllByRole('listitem').map((li) => li.textContent);
    expect(itens).toContain('Pendente 0');
  });

  it('legend below é o padrão e inline e none mudam a legenda', () => {
    const { container, rerender } = render(<SegmentedProgress label="D" segments={segments} />);
    expect(container.firstElementChild?.getAttribute('data-legend')).toBe('below');
    rerender(<SegmentedProgress label="D" segments={segments} legend="inline" />);
    expect(container.firstElementChild?.getAttribute('data-legend')).toBe('inline');
    expect(screen.getAllByRole('listitem')).toHaveLength(3);
    rerender(<SegmentedProgress label="D" segments={segments} legend="none" />);
    expect(screen.queryAllByRole('listitem')).toHaveLength(0);
  });

  it('cada tom leva o data-tone', () => {
    const { container } = render(<SegmentedProgress label="D" segments={segments} />);
    expect(bars(container).map((el) => el.getAttribute('data-tone'))).toEqual([
      'success',
      'primary',
    ]);
  });

  it('com onSegmentClick os segmentos são botões e chamam com o id', async () => {
    const user = userEvent.setup();
    const onSegmentClick = vi.fn();
    render(<SegmentedProgress label="D" segments={segments} onSegmentClick={onSegmentClick} />);
    await user.click(screen.getByRole('button', { name: 'Outra: 2' }));
    expect(onSegmentClick).toHaveBeenCalledWith('oth');
    expect(screen.getAllByRole('button')).toHaveLength(2);
  });

  it('com onSegmentClick o contêiner vira group', () => {
    render(<SegmentedProgress label="D" segments={segments} onSegmentClick={vi.fn()} />);
    expect(screen.getByRole('group')).toBeTruthy();
    expect(screen.queryByRole('img')).toBeNull();
  });

  it('soma zero mostra a barra vazia sem NaN', () => {
    const vazios = segments.map((segment) => ({ ...segment, value: 0 }));
    const { container } = render(<SegmentedProgress label="D" segments={vazios} />);
    expect(bars(container)).toHaveLength(0);
    expect(container.innerHTML).not.toContain('NaN');
  });

  it('sem violação de axe', async () => {
    const { container } = render(<SegmentedProgress label="Decisões" segments={segments} />);
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
