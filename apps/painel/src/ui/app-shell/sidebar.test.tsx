import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createRef } from 'react';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { NavItem, RenderNavLink } from './nav.types';
import { Sidebar } from './sidebar';
import css from './sidebar.module.css?raw';

afterEach(cleanup);

const Icon = () => <svg aria-hidden="true" />;

const items: readonly NavItem[] = [
  { id: 'inicio', label: 'Início', icon: <Icon />, href: '#inicio', current: true },
  { id: 'estudar', label: 'Estudar', icon: <Icon />, href: '#estudar' },
  { id: 'revisar', label: 'Revisar', icon: <Icon />, href: '#revisar', badge: '3' },
  { id: 'simulados', label: 'Simulados', icon: <Icon />, href: '#simulados' },
];

describe('Sidebar', () => {
  it('shows the brand, the Principal navigation and the footer', () => {
    render(<Sidebar brand={<span>Synestia</span>} items={items} footer={<span>Rodapé</span>} />);
    const nav = screen.getByRole('navigation', { name: 'Principal' });
    expect(nav).not.toBeNull();
    expect(screen.getByRole('link', { name: 'Início' }).getAttribute('aria-current')).toBe('page');
    for (const label of ['Estudar', 'Revisar 3', 'Simulados']) {
      expect(screen.getByRole('link', { name: label }).hasAttribute('aria-current')).toBe(false);
    }
    expect(screen.getByText('Synestia')).not.toBeNull();
    expect(screen.getByText('Rodapé')).not.toBeNull();
  });

  it('accepts another navigation label', () => {
    render(<Sidebar brand="Synestia" items={items} labels={{ navigation: 'Main' }} />);
    expect(screen.getByRole('navigation', { name: 'Main' })).not.toBeNull();
  });

  it('traps the focus in the open drawer and closes with Escape', async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(<Sidebar brand="Synestia" items={items} drawer open onClose={onClose} />);
    const first = screen.getByRole('link', { name: 'Início' });
    expect(document.activeElement).toBe(first);
    screen.getByRole('link', { name: 'Simulados' }).focus();
    await user.tab();
    expect(document.activeElement).toBe(first);
    await user.tab({ shift: true });
    expect(document.activeElement).toBe(screen.getByRole('link', { name: 'Simulados' }));
    await user.keyboard('{Escape}');
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('is inert while the drawer is closed', () => {
    const { container } = render(
      <Sidebar brand="Synestia" items={items} drawer open={false} onClose={vi.fn()} />,
    );
    expect(container.querySelector('aside')?.hasAttribute('inert')).toBe(true);
  });

  it('closes the drawer when a link is chosen', async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(<Sidebar brand="Synestia" items={items} drawer open onClose={onClose} />);
    await user.click(screen.getByRole('link', { name: 'Estudar' }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('renders links with renderLink and falls back to anchors', () => {
    const renderLink = vi.fn<RenderNavLink>((item, props) => (
      <a
        href={item.href}
        data-router=""
        className={props.className}
        aria-current={props['aria-current']}
      >
        {props.children}
      </a>
    ));
    const { unmount } = render(<Sidebar brand="Synestia" items={items} renderLink={renderLink} />);
    expect(renderLink).toHaveBeenCalledTimes(items.length);
    const current = screen.getByRole('link', { name: 'Início' });
    expect(current.hasAttribute('data-router')).toBe(true);
    expect(current.getAttribute('aria-current')).toBe('page');
    expect(current.className).not.toBe('');
    expect(renderLink.mock.calls[1]?.[1]['aria-current']).toBeUndefined();
    unmount();
    render(<Sidebar brand="Synestia" items={items} />);
    const links = screen.getAllByRole('link');
    expect(links.map((link) => link.getAttribute('href'))).toEqual(items.map((item) => item.href));
    for (const link of links) expect(link.tagName.toLowerCase()).toBe('a');
  });

  it('has no axe violations', async () => {
    const { container } = render(
      <Sidebar brand="Synestia" items={items} footer={<button type="button">Ajustes</button>} />,
    );
    expect((await axe.run(container, { rules: { 'color-contrast': { enabled: false } } })).violations).toEqual([]);
  });

  it('passes className, style and data attributes to the root', () => {
    render(
      <Sidebar
        brand="Synestia"
        items={items}
        className="extra"
        style={{ marginTop: '4px' }}
        data-testid="raiz"
      />,
    );
    const root = screen.getByTestId('raiz');
    expect(root.tagName.toLowerCase()).toBe('aside');
    expect(root.className).toMatch('extra');
    expect(root.style.marginTop).toBe('4px');
  });

  it('forwards the ref to the root', () => {
    const ref = createRef<HTMLElement>();
    render(<Sidebar ref={ref} brand="Synestia" items={items} />);
    expect(ref.current?.tagName.toLowerCase()).toBe('aside');
  });

  const withSlot = (
    <Sidebar brand="Synestia" items={items} footer={<span>Rodapé</span>}>
      <section aria-label="Em andamento">
        <a href="#spec-1">SPEC-001</a>
      </section>
    </Sidebar>
  );

  it('draws children after the items and before the footer', () => {
    render(withSlot);
    const nav = screen.getByRole('navigation', { name: 'Principal' });
    const slot = screen.getByRole('region', { name: 'Em andamento' });
    const footer = screen.getByText('Rodapé');
    expect(nav.contains(slot)).toBe(false);
    expect(nav.compareDocumentPosition(slot) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
    expect(slot.compareDocumentPosition(footer) & Node.DOCUMENT_POSITION_FOLLOWING).not.toBe(0);
    expect(slot.parentElement?.tagName.toLowerCase()).not.toBe('aside');
    expect(slot.parentElement?.parentElement?.tagName.toLowerCase()).toBe('aside');
  });

  it('keeps the layout without children', () => {
    const { unmount } = render(
      <Sidebar brand="Synestia" items={items} footer={<span>Rodapé</span>} />,
    );
    const nav = screen.getByRole('navigation', { name: 'Principal' });
    expect(nav.parentElement?.children).toHaveLength(3);
    expect(nav.className).not.toMatch(/navWithSlot/);
    unmount();
    render(withSlot);
    expect(screen.getByRole('navigation', { name: 'Principal' }).className).toMatch(/navWithSlot/);
  });

  it('has no axe violations with children', async () => {
    const { container } = render(withSlot);
    expect((await axe.run(container, { rules: { 'color-contrast': { enabled: false } } })).violations).toEqual([]);
  });

  it('styles the slot only with tokens', () => {
        expect(css).toMatch(/\.navWithSlot\s*\{[^}]*flex:\s*none;[^}]*overflow-y:\s*visible/);
    expect(css).toMatch(/\.slot\s*\{[^}]*overflow-y:\s*auto/);
    expect(css).not.toContain('rgb(');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|\d+(\.\d+)?px|\d+ms/i);
  });
});
