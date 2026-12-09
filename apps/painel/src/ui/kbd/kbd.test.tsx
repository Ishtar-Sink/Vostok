import { cleanup, render, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { Kbd } from './kbd';

afterEach(cleanup);

describe('Kbd', () => {
  it('renderiza um elemento kbd com o texto', () => {
    render(<Kbd>Esc</Kbd>);
    const key = screen.getByText('Esc');
    expect(key.tagName).toBe('KBD');
  });

  it('repassa className e atributos', () => {
    render(<Kbd className="extra" data-testid="tecla" title="Sair">K</Kbd>);
    const key = screen.getByTestId('tecla');
    expect(key.className).toContain('extra');
    expect(key.getAttribute('title')).toBe('Sair');
  });

  it('sem violação de axe', async () => {
    const { container } = render(<Kbd>Ctrl</Kbd>);
    expect((await axe.run(container)).violations).toEqual([]);
  });
});
