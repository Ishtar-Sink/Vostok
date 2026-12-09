import { render, screen, cleanup } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { createRef } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CloseIcon } from '../icons/interface-icons';
import { IconButton } from './icon-button';
import styles from './icon-button.module.css';

afterEach(cleanup);

describe('IconButton', () => {
  it('é um botão com o nome acessível e type button', () => {
    render(<IconButton aria-label="Fechar" icon={<CloseIcon />} />);
    const button = screen.getByRole('button', { name: 'Fechar' });
    expect(button.getAttribute('type')).toBe('button');
  });

  it('o ícone fica escondido dentro de um span aria-hidden', () => {
    render(<IconButton aria-label="Fechar" icon={<CloseIcon />} />);
    const wrapper = screen.getByRole('button').querySelector('span');
    expect(wrapper?.getAttribute('aria-hidden')).toBe('true');
    expect(wrapper?.querySelector('svg')).not.toBeNull();
  });

  it('variant padrão é ghost e secondary troca a classe', () => {
    const { rerender } = render(<IconButton aria-label="Fechar" icon={<CloseIcon />} />);
    const button = screen.getByRole('button');
    expect(button.classList.contains(styles.ghost as string)).toBe(true);
    rerender(<IconButton aria-label="Fechar" icon={<CloseIcon />} variant="secondary" />);
    expect(button.classList.contains(styles.secondary as string)).toBe(true);
    expect(button.classList.contains(styles.ghost as string)).toBe(false);
  });

  it('clique e Enter e Espaço acionam onClick', async () => {
    const user = userEvent.setup();
    const onClick = vi.fn();
    render(<IconButton aria-label="Fechar" icon={<CloseIcon />} onClick={onClick} />);
    await user.click(screen.getByRole('button'));
    screen.getByRole('button').focus();
    expect(document.activeElement).toBe(screen.getByRole('button'));
    await user.keyboard('{Enter}');
    await user.keyboard(' ');
    expect(onClick).toHaveBeenCalledTimes(3);
  });

  it('desabilitado não aciona', async () => {
    const user = userEvent.setup();
    const onClick = vi.fn();
    render(<IconButton aria-label="Fechar" icon={<CloseIcon />} disabled onClick={onClick} />);
    await user.click(screen.getByRole('button'));
    expect(onClick).not.toHaveBeenCalled();
  });

  it('repassa className, atributos e ref', () => {
    const ref = createRef<HTMLButtonElement>();
    render(
      <IconButton
        aria-label="Fechar"
        icon={<CloseIcon />}
        className="extra"
        data-teste="x"
        ref={ref}
      />,
    );
    const button = screen.getByRole('button');
    expect(button.classList.contains('extra')).toBe(true);
    expect(button.getAttribute('data-teste')).toBe('x');
    expect(ref.current).toBe(button);
  });

  it('passa no axe', async () => {
    const { container } = render(<IconButton aria-label="Fechar" icon={<CloseIcon />} />);
    const { violations } = await axe.run(container);
    expect(violations).toEqual([]);
  });
});
