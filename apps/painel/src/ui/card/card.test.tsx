import { cleanup, render } from '@testing-library/react';
import axe from 'axe-core';
import { createRef } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { Card } from './card';
import css from './card.module.css?raw';

afterEach(cleanup);

describe('Card', () => {
  it('usa a raiz div por padrão e section com as', () => {
    const { container, rerender } = render(<Card>Texto</Card>);
    expect(container.firstElementChild?.tagName).toBe('DIV');
    rerender(<Card as="section">Texto</Card>);
    expect(container.firstElementChild?.tagName).toBe('SECTION');
  });

  it('o tom aplica a classe do tom e o padrão não', () => {
    const { container, rerender } = render(<Card tone="danger">Texto</Card>);
    expect(container.firstElementChild?.className).toMatch(/danger/);
    rerender(<Card>Texto</Card>);
    expect(container.firstElementChild?.className).not.toMatch(/danger/);
  });

  it('repassa ref e atributos', () => {
    const ref = createRef<HTMLDivElement>();
    const { container } = render(
      <Card ref={ref} data-x="1">
        Texto
      </Card>,
    );
    expect(ref.current).toBe(container.firstElementChild);
    expect(ref.current?.getAttribute('data-x')).toBe('1');
  });

  it('a borda usa o espaço do tema', () => {
    expect(css).toContain('border: calc(var(--space) / 4) solid var(--border)');
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <Card as="section" aria-label="Resumo">
          Texto
        </Card>
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
