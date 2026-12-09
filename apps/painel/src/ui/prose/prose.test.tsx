import { afterEach, describe, expect, it } from 'vitest';
import axe from 'axe-core';
import css from './prose.module.css?raw';
import { createRef } from 'react';
import { cleanup, render, screen } from '@testing-library/react';
import { Prose } from './prose';

const MARKDOWN = [
  '# Título',
  '',
  '- Um',
  '- Dois',
  '',
  '| Fração | Decimal |',
  '|---|---|',
  '| 1/2 | 0,5 |',
  '',
  '[Material externo](https://exemplo.com)',
  '',
  '![Gráfico de frações](https://exemplo.com/grafico.png)',
].join('\n');

const DANGEROUS = [
  '<script>alert(1)</script>',
  '',
  '<img src=x onerror="alert(1)">',
  '',
  '[clique](javascript:alert(1))',
].join('\n');

async function violacoes(container: HTMLElement) {
  const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
  return resultado.violations.map((violacao) => violacao.id);
}

afterEach(cleanup);

describe('Prose', () => {
  it('renderiza o markdown como elementos', () => {
    render(<Prose markdown={MARKDOWN} />);
    expect(screen.getByRole('heading', { name: 'Título' })).not.toBeNull();
    expect(screen.getByRole('list')).not.toBeNull();
    expect(screen.getByRole('table')).not.toBeNull();
    expect(screen.getByRole('link', { name: 'Material externo' }).getAttribute('rel')).toBe(
      'noopener noreferrer',
    );
    expect(screen.getByRole('img', { name: 'Gráfico de frações' }).getAttribute('loading')).toBe(
      'lazy',
    );
  });

  it('estiliza os filhos quando não há markdown', () => {
    render(
      <Prose data-testid="raiz">
        <p>Texto</p>
      </Prose>,
    );
    expect(screen.getByTestId('raiz').contains(screen.getByText('Texto'))).toBe(true);
  });

  it('descarta HTML cru e endereços perigosos', () => {
    const { container } = render(<Prose markdown={DANGEROUS} />);
    expect(container.querySelector('script')).toBeNull();
    for (const node of Array.from(container.querySelectorAll('*'))) {
      expect(node.getAttributeNames().some((name) => name.startsWith('on'))).toBe(false);
    }
    for (const link of Array.from(container.querySelectorAll('[href]'))) {
      expect(link.getAttribute('href')?.trim().toLowerCase()).not.toMatch(/^javascript:/);
    }
    expect(container.textContent).not.toContain('alert(1)</script>');
  });

  it('usa o tamanho de leitura', () => {
    const { rerender } = render(<Prose data-testid="raiz" markdown="Texto" size="reading" />);
    expect(screen.getByTestId('raiz').className).toMatch(/reading/);
    rerender(<Prose data-testid="raiz" markdown="Texto" />);
    expect(screen.getByTestId('raiz').className).toMatch(/base/);
  });

  it('mantém a medida de leitura e rola tabelas largas', () => {
    expect(css).toMatch(/\.root\s*\{[^}]*max-width:\s*68ch/);
    expect(css).toMatch(/\.root\s*\{[^}]*line-height:\s*var\(--line-height-relaxed/);
    expect(css).toMatch(/\.tableWrap\s*\{[^}]*overflow-x:\s*auto/);
    expect(css).toMatch(/img\s*\{[^}]*max-width:\s*100%/);
    expect(css).toMatch(/\.reading\s*\{[^}]*font-size:\s*var\(--font-size-lg\)/);
    expect(css).toMatch(/\.base\s*\{[^}]*font-size:\s*var\(--font-size-base\)/);
  });

  it('não tem violações do axe', async () => {
    const { container } = render(<Prose markdown={MARKDOWN} />);
    expect(await violacoes(container)).toEqual([]);
  });

  it('passa className, style e atributos data à raiz', () => {
    render(<Prose className="extra" style={{ marginTop: '4px' }} data-testid="raiz" />);
    const root = screen.getByTestId('raiz');
    expect(root.tagName.toLowerCase()).toBe('div');
    expect(root.classList.contains('extra')).toBe(true);
    expect(root.style.marginTop).toBe('4px');
  });

  it('repassa o ref à raiz', () => {
    const ref = createRef<HTMLDivElement>();
    render(<Prose ref={ref} data-testid="raiz" markdown="Texto" />);
    expect(ref.current).toBe(screen.getByTestId('raiz'));
  });
});
