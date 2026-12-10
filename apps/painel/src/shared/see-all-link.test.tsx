import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import axe from 'axe-core';
import css from './see-all-link.module.css?raw';
import { SeeAllLink } from './see-all-link';

describe('SeeAllLink', () => {
  afterEach(() => {
    cleanup();
    window.history.replaceState(null, '', '/');
  });

  it('o nome acessível é Ver todas (N) e leva ao destino', () => {
    render(<SeeAllLink href="/projetos" count={9} />);
    const link = screen.getByRole('link', { name: 'Ver todas (9)' });
    expect(link.getAttribute('href')).toBe('/projetos');
  });

  it('mostra a contagem numa pílula e a seta, ambas fora do nome acessível', () => {
    const { container } = render(<SeeAllLink href="/projetos" count={12} />);
    const link = screen.getByRole('link', { name: 'Ver todas (12)' });
    expect(link.textContent).toBe('Ver todas12');
    expect(container.querySelector('[aria-hidden="true"]')?.textContent).toBe('12');
    expect(container.querySelector('svg[aria-hidden="true"]')).not.toBeNull();
  });

  it('o clique navega dentro do painel, sem recarregar', () => {
    render(<SeeAllLink href="/projetos?pendencia=1" count={12} />);
    fireEvent.click(screen.getByRole('link', { name: 'Ver todas (12)' }));
    expect(window.location.pathname + window.location.search).toBe('/projetos?pendencia=1');
  });

  it('block ocupa a largura e aceita classe extra', () => {
    render(<SeeAllLink href="/projetos" count={9} block className="extra" />);
    const link = screen.getByRole('link', { name: 'Ver todas (9)' });
    expect(link.className).toMatch(/block/);
    expect(link.className).toMatch(/extra/);
  });

  it('estilo só com tokens, com hover e foco visível', () => {
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/\.root:hover\s*\{[^}]*background:\s*var\(--primary-soft\)/);
    expect(css).toMatch(/\.root:focus-visible\s*\{[^}]*outline:[^;]*var\(--primary\)/);
    expect(css).toMatch(/\.root\s*\{[^}]*min-height:\s*var\(--tap-min\)/);
  });

  it('sem violação de axe', async () => {
    const { container } = render(<SeeAllLink href="/projetos" count={9} />);
    const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(result.violations).toEqual([]);
  });
});
