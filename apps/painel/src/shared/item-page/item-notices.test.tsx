import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { ItemNotices } from './item-notices';

afterEach(cleanup);

describe('ItemNotices', () => {
  it('mostra um aviso por item, com o título e o texto', () => {
    render(<ItemNotices notices={[{ tone: 'warning', title: 'Bloqueada', text: 'regressão' }, { tone: 'info', title: 'Em espera', text: 'Espera TASK-03' }]} />);
    const notices = screen.getAllByRole('complementary');
    expect(notices.length).toBe(2);
    expect(notices[0].textContent).toContain('Bloqueada');
    expect(notices[0].textContent).toContain('regressão');
    expect(notices[1].textContent).toContain('Em espera');
  });

  it('sem avisos não renderiza nada', () => {
    const { container } = render(<ItemNotices notices={[]} />);
    expect(container.firstChild).toBeNull();
  });
});
