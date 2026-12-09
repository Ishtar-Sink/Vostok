import { render, screen, cleanup } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import cardStyles from '../card/card.module.css';
import { CardButton } from './card-button';
import { CardLink } from './card-link';

afterEach(cleanup);

describe('CardLink e CardButton', () => {
  it('CardLink é um link com o href e o nome do conteúdo', () => {
    render(<CardLink href="/spec">Ver a spec</CardLink>);
    const link = screen.getByRole('link', { name: 'Ver a spec' });
    expect(link.getAttribute('href')).toBe('/spec');
  });

  it('o tom primary soma a classe do tom do Card', () => {
    const { rerender } = render(
      <CardLink href="/a" tone="primary">
        A
      </CardLink>,
    );
    const link = screen.getByRole('link');
    expect(link.classList.contains(cardStyles.primary as string)).toBe(true);
    rerender(<CardLink href="/a">A</CardLink>);
    expect(link.classList.contains(cardStyles.primary as string)).toBe(false);
    expect(link.classList.contains(cardStyles.root as string)).toBe(true);
  });

  it('Enter no link aciona o clique', async () => {
    const user = userEvent.setup();
    const onClick = vi.fn((event: { preventDefault: () => void }) => {
      event.preventDefault();
    });
    render(
      <CardLink href="/a" onClick={onClick}>
        A
      </CardLink>,
    );
    await user.tab();
    await user.keyboard('{Enter}');
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it('CardButton é um botão type button por padrão', () => {
    render(<CardButton>Abrir</CardButton>);
    expect(screen.getByRole('button', { name: 'Abrir' }).getAttribute('type')).toBe('button');
  });

  it('Espaço e Enter acionam o CardButton', async () => {
    const user = userEvent.setup();
    const onClick = vi.fn();
    render(<CardButton onClick={onClick}>Abrir</CardButton>);
    await user.tab();
    await user.keyboard('{Enter}');
    await user.keyboard(' ');
    expect(onClick).toHaveBeenCalledTimes(2);
  });

  it('repassa className e atributos', () => {
    render(
      <>
        <CardLink href="/a" className="extra" data-teste="x">
          A
        </CardLink>
        <CardButton className="extra2" data-teste="y">
          B
        </CardButton>
      </>,
    );
    const link = screen.getByRole('link');
    const button = screen.getByRole('button');
    expect(link.classList.contains('extra')).toBe(true);
    expect(link.getAttribute('data-teste')).toBe('x');
    expect(button.classList.contains('extra2')).toBe(true);
    expect(button.getAttribute('data-teste')).toBe('y');
  });

  it('passa no axe', async () => {
    const { container } = render(
      <main>
        <CardLink href="/a">Ver a spec</CardLink>
        <CardButton>Abrir</CardButton>
      </main>,
    );
    const { violations } = await axe.run(container);
    expect(violations).toEqual([]);
  });
});
