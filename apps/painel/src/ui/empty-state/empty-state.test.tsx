import { cleanup, render, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { EmptyState } from './empty-state';
import css from './empty-state.module.css?raw';

afterEach(cleanup);

describe('EmptyState', () => {
  it('mostra título e descrição', () => {
    render(<EmptyState title="Nada aqui" description="Crie o primeiro item." />);
    expect(screen.getByText('Nada aqui')).toBeTruthy();
    expect(screen.getByText('Crie o primeiro item.')).toBeTruthy();
  });

  it('mostra a ação só quando existe', () => {
    const { unmount } = render(
      <EmptyState title="Nada aqui" description="d" action={<button type="button">Criar</button>} />,
    );
    expect(screen.getByRole('button', { name: 'Criar' })).toBeTruthy();
    unmount();
    render(<EmptyState title="Nada aqui" description="d" />);
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('className, style e atributos vão para a raiz', () => {
    const { container } = render(
      <EmptyState title="t" description="d" className="extra" style={{ margin: '2px' }} data-x="1" />,
    );
    const root = container.firstElementChild as HTMLElement;
    expect(root.className).toMatch(/extra/);
    expect(root.style.margin).toBe('2px');
    expect(root.getAttribute('data-x')).toBe('1');
  });

  it('o peso do título vem do token', () => {
    expect(css).toContain('font-weight: var(--font-weight-bold, 700)');
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <EmptyState title="Nada aqui" description="Crie o primeiro item." action={<button type="button">Criar</button>} />
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
