import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { ProjectLine } from './project-line';

afterEach(() => { cleanup(); history.replaceState(null, '', '/'); });

describe('ProjectLine', () => {
  it('mostra o projeto com link e a onda', () => {
    const { container } = render(<ProjectLine project="PRJ-001" wave="2" />);
    expect(screen.getByRole('link', { name: 'PRJ-001' }).getAttribute('href')).toBe('/projetos/PRJ-001');
    expect(container.textContent).toContain('Onda 2');
  });

  it('sem onda mostra só o projeto', () => {
    for (const wave of [undefined, '']) {
      const { container } = render(<ProjectLine project="PRJ-001" wave={wave} />);
      expect(screen.getByRole('link', { name: 'PRJ-001' })).toBeTruthy();
      expect(container.textContent).not.toContain('Onda');
      cleanup();
    }
  });

  it('sem projeto não mostra nada', () => {
    for (const project of [undefined, '']) {
      const { container } = render(<ProjectLine project={project} wave="2" />);
      expect(container.firstChild).toBeNull();
      cleanup();
    }
  });

  it('o clique no link usa o roteador', () => {
    render(<ProjectLine project="PRJ-001" wave="2" />);
    fireEvent.click(screen.getByRole('link', { name: 'PRJ-001' }));
    expect(window.location.pathname).toBe('/projetos/PRJ-001');
  });
});
