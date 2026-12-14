import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Tabs } from './tabs';
import css from './tabs.module.css?raw';

afterEach(cleanup);

const abas = [
  { id: 'a', label: 'Resumo', panel: <p>Painel A</p> },
  { id: 'b', label: 'Arquivos', count: 0, panel: <p>Painel B</p> },
  { id: 'c', label: 'Notas', panel: <p>Painel C</p> },
];

describe('Tabs', () => {
  it('a primeira aba abre por padrão', () => {
    render(<Tabs label="Seções" tabs={abas} />);
    expect(screen.getByRole('tab', { name: 'Resumo' }).getAttribute('aria-selected')).toBe('true');
    expect(screen.getByText('Painel A')).toBeTruthy();
  });

  it('a contagem aparece, inclusive o zero', () => {
    render(<Tabs label="Seções" tabs={abas} />);
    expect(screen.getByRole('tab', { name: 'Arquivos (0)'})).toBeTruthy();
  });

  it('clique troca o painel e chama onChange com o id', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Tabs label="Seções" tabs={abas} onChange={onChange} />);
    await user.click(screen.getByRole('tab', { name: 'Notas' }));
    expect(onChange).toHaveBeenCalledWith('c');
    expect(screen.getByText('Painel C')).toBeTruthy();
    expect(screen.queryByText('Painel A')).toBeNull();
  });

  it('setas, Home e End movem o foco', async () => {
    const user = userEvent.setup();
    render(<Tabs label="Seções" tabs={abas} />);
    screen.getByRole('tab', { name: 'Resumo' }).focus();
    await user.keyboard('{ArrowRight}');
    expect(document.activeElement).toBe(screen.getByRole('tab', { name: 'Arquivos (0)'}));
    await user.keyboard('{End}');
    expect(document.activeElement).toBe(screen.getByRole('tab', { name: 'Notas' }));
    await user.keyboard('{Home}');
    expect(document.activeElement).toBe(screen.getByRole('tab', { name: 'Resumo' }));
    await user.keyboard('{ArrowLeft}');
    expect(document.activeElement).toBe(screen.getByRole('tab', { name: 'Notas' }));
  });

  it('variant pill usa a classe pill', () => {
    const { rerender } = render(<Tabs label="Seções" tabs={abas} variant="pill" />);
    expect(screen.getByRole('tab', { name: 'Resumo' }).className).toMatch(/pill/);
    rerender(<Tabs label="Seções" tabs={abas} />);
    expect(screen.getByRole('tab', { name: 'Resumo' }).className).not.toMatch(/pill/);
  });

  it('atributos vão para a raiz', () => {
    render(<Tabs label="Seções" tabs={abas} data-testid="abas" />);
    expect(screen.getByTestId('abas').contains(screen.getByRole('tablist'))).toBe(true);
  });

  it('a contagem alinha números', () => {
    expect(css).toMatch(/\.count\s*\{[^}]*font-variant-numeric:\s*tabular-nums/);
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <Tabs label="Seções" tabs={abas} />
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });

  it('o nome acessível separa o rótulo da contagem', () => {
    render(<Tabs label="Seções" tabs={abas} />);
    expect(screen.getByRole('tab', { name: 'Arquivos (0)' })).toBeTruthy();
    expect(screen.getByRole('tab', { name: 'Resumo' })).toBeTruthy();
  });
});
