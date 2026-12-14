import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import tokens from '../../theme/tokens.css?raw';
import { CardTabs } from './card-tabs';
import css from './item-page.module.css?raw';

afterEach(cleanup);

const tabs = [
  { id: 'a', label: 'Execução', panel: 'corpo a' },
  { id: 'b', label: 'Verificação', panel: 'corpo b' },
];

describe('CardTabs', () => {
  it('as partes são pílulas, com a primeira aberta', () => {
    render(<CardTabs label="Partes" tabs={tabs} />);
    const items = screen.getAllByRole('tab');
    expect(items.length).toBe(2);
    for (const item of items) expect(item.className).toMatch(/pill/);
    expect(items[0].getAttribute('aria-selected')).toBe('true');
    expect(screen.getByText('corpo a')).toBeTruthy();
    expect(screen.queryByText('corpo b')).toBeNull();
  });

  it('a pílula tem 32 px de altura', () => {
    expect(css).toMatch(/\.subtabs \[role='tab'\] \{[^}]*min-height: var\(--s8\)/);
    expect(tokens).toMatch(/--space: 4px/);
    expect(tokens).toMatch(/--s8: calc\(var\(--space\) \* 8\)/);
  });

  it('a raiz leva a classe das pílulas menores', () => {
    const { container } = render(<CardTabs label="Partes" tabs={tabs} />);
    expect((container.firstElementChild as HTMLElement).className).toMatch(/subtabs/);
  });

  it('controlado, chama onChange e troca a parte', () => {
    const onChange = vi.fn();
    render(<CardTabs label="Partes" tabs={tabs} value="b" onChange={onChange} />);
    expect(screen.getByText('corpo b')).toBeTruthy();
    fireEvent.click(screen.getByRole('tab', { name: 'Execução' }));
    expect(onChange).toHaveBeenCalledWith('a');
  });

  it('sem violação de axe', async () => {
    const { container } = render(<CardTabs label="Partes" tabs={tabs} />);
    const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(result.violations).toEqual([]);
  });
});
