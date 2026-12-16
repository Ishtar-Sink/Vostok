import { cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { Marked } from './search-mark';

afterEach(cleanup);

describe('Marked', () => {
  it('marca cada trecho com o elemento mark', () => {
    const { container } = render(<Marked text="Horário de corte" terms={['horario']} />);
    const marks = container.querySelectorAll('mark');
    expect(marks).toHaveLength(1);
    expect(marks[0]?.textContent).toBe('Horário');
  });

  it('sem termos devolve o texto puro', () => {
    const { container } = render(<Marked text="Horário de corte" terms={[]} />);
    expect(container.querySelector('mark')).toBeNull();
    expect(container.textContent).toBe('Horário de corte');
  });
});
