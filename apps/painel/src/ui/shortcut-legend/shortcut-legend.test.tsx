import { cleanup, render, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { ShortcutLegend } from './shortcut-legend';

afterEach(cleanup);

const items = [
  { keys: ['Ctrl', 'K'], description: 'Abrir a busca' },
  { keys: ['Esc'], description: 'Fechar' },
];

describe('ShortcutLegend', () => {
  it('lista com o nome de label e um item por atalho', () => {
    render(<ShortcutLegend label="Atalhos" items={items} />);
    const list = screen.getByRole('list', { name: 'Atalhos' });
    expect(within(list).getAllByRole('listitem')).toHaveLength(2);
  });

  it('cada tecla de keys é um kbd', () => {
    const { container } = render(<ShortcutLegend label="Atalhos" items={items} />);
    const keys = Array.from(container.querySelectorAll('kbd')).map((key) => key.textContent);
    expect(keys).toEqual(['Ctrl', 'K', 'Esc']);
  });

  it('as teclas de um atalho aparecem em ordem separadas por mais', () => {
    render(<ShortcutLegend label="Atalhos" items={items} />);
    const first = screen.getAllByRole('listitem')[0];
    expect(first.querySelectorAll('kbd')[0].textContent).toBe('Ctrl');
    const separator = first.querySelector('[aria-hidden="true"]');
    expect(separator?.textContent).toBe('+');
    expect(first.querySelectorAll('[aria-hidden="true"]')).toHaveLength(1);
  });

  it('a descrição aparece ao lado das teclas', () => {
    render(<ShortcutLegend label="Atalhos" items={items} />);
    const first = screen.getAllByRole('listitem')[0];
    expect(within(first).getByText('Abrir a busca')).toBeTruthy();
  });

  it('layout inline é o padrão e grid vira data-layout grid', () => {
    const { rerender } = render(<ShortcutLegend label="Atalhos" items={items} />);
    expect(screen.getByRole('list').getAttribute('data-layout')).toBe('inline');
    rerender(<ShortcutLegend label="Atalhos" items={items} layout="grid" />);
    expect(screen.getByRole('list').getAttribute('data-layout')).toBe('grid');
  });

  it('sem violação de axe', async () => {
    const { container } = render(<ShortcutLegend label="Atalhos" items={items} />);
    expect((await axe.run(container)).violations).toEqual([]);
  });
});
