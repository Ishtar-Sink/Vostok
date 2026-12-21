import { render, cleanup } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import * as icons from './index';

const VIEW_ICONS = ['ListIcon', 'GridIcon', 'ShelfIcon', 'TableIcon', 'DayIcon', 'TimelineIcon'];
const interfaceIcons = Object.entries(icons).filter(([name]) => !VIEW_ICONS.includes(name));

afterEach(cleanup);

describe('ícones da interface', () => {
  it('exporta os 45 ícones', () => {
    expect(Object.keys(icons).length).toBe(45);
    expect(icons.HomeIcon).toBeTypeOf('function');
    expect(icons.KanbanIcon).toBeTypeOf('function');
    expect(icons.ListIcon).toBeTypeOf('function');
    expect(icons.LockIcon).toBeTypeOf('function');
  });

  it('cada ícone é um svg decorativo de 20 px', () => {
    for (const [name, Icon] of interfaceIcons) {
      const { container, unmount } = render(<Icon />);
      const svg = container.querySelector('svg');
      expect(svg?.getAttribute('aria-hidden'), name).toBe('true');
      expect(svg?.getAttribute('focusable'), name).toBe('false');
      expect(svg?.getAttribute('width'), name).toBe('20');
      expect(svg?.getAttribute('height'), name).toBe('20');
      unmount();
    }
  });

  it('size 16 e 24 mudam o lado', () => {
    const small = render(<icons.HomeIcon size={16} />);
    expect(small.container.querySelector('svg')?.getAttribute('width')).toBe('16');
    const large = render(<icons.HomeIcon size={24} />);
    expect(large.container.querySelector('svg')?.getAttribute('height')).toBe('24');
  });

  it('aria-hidden não é sobrescrito', () => {
    const { container } = render(<icons.HomeIcon aria-hidden="false" />);
    expect(container.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true');
  });

  it('repassa className', () => {
    const { container } = render(<icons.HomeIcon className="extra" />);
    expect(container.querySelector('svg')?.classList.contains('extra')).toBe(true);
  });

  it('um botão com ícone passa no axe', async () => {
    const { container } = render(
      <button aria-label="Início">
        <icons.HomeIcon />
      </button>,
    );
    const { violations } = await axe.run(container);
    expect(violations).toEqual([]);
  });
});
