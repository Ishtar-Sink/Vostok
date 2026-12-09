import { render, cleanup } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { DayIcon, GridIcon, ListIcon, ShelfIcon, TableIcon, TimelineIcon } from './view-icons';

const VIEW_ICONS = { ListIcon, GridIcon, ShelfIcon, TableIcon, DayIcon, TimelineIcon };

afterEach(cleanup);

describe('ícones de visão', () => {
  it('cada ícone de visão tem 18 px, é decorativo e usa currentColor', () => {
    for (const [name, Icon] of Object.entries(VIEW_ICONS)) {
      const { container, unmount } = render(<Icon />);
      const svg = container.querySelector('svg');
      expect(svg?.getAttribute('width'), name).toBe('18');
      expect(svg?.getAttribute('aria-hidden'), name).toBe('true');
      expect(svg?.getAttribute('stroke'), name).toBe('currentColor');
      unmount();
    }
  });

  it('size muda o lado', () => {
    const { container } = render(<ListIcon size={24} />);
    expect(container.querySelector('svg')?.getAttribute('width')).toBe('24');
  });

  it('repassa className e não sobrescreve aria-hidden', () => {
    const { container } = render(<GridIcon className="extra" aria-hidden="false" />);
    const svg = container.querySelector('svg');
    expect(svg?.classList.contains('extra')).toBe(true);
    expect(svg?.getAttribute('aria-hidden')).toBe('true');
  });

  it('um botão com ícone passa no axe', async () => {
    const { container } = render(
      <button aria-label="Lista">
        <ListIcon />
      </button>,
    );
    const { violations } = await axe.run(container);
    expect(violations).toEqual([]);
  });
});
