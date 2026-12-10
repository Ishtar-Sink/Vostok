import { act, cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AppShell } from './app-shell';
import type { AppShellProps } from './app-shell.types';
import type { NavItem } from './nav.types';
import css from './app-shell.module.css?raw';

afterEach(cleanup);

const Icon = () => <svg aria-hidden="true" />;

const items: readonly NavItem[] = [
  { id: 'inicio', label: 'Início', icon: <Icon />, href: '#inicio', current: true },
  { id: 'estudar', label: 'Estudar', icon: <Icon />, href: '#estudar' },
  { id: 'revisar', label: 'Revisar', icon: <Icon />, href: '#revisar', badge: '3' },
  { id: 'simulados', label: 'Simulados', icon: <Icon />, href: '#simulados' },
];

// O jsdom não implementa o matchMedia: a largura vem de um falso controlado pelo teste.
let compact = false;
const listeners = new Set<() => void>();

function setCompact(value: boolean) {
  act(() => {
    compact = value;
    for (const listener of listeners) listener();
  });
}

beforeEach(() => {
  compact = false;
  listeners.clear();
  vi.stubGlobal('matchMedia', (query: string) => ({
    media: query,
    get matches() {
      return compact;
    },
    addEventListener: (_: string, listener: () => void) => listeners.add(listener),
    removeEventListener: (_: string, listener: () => void) => listeners.delete(listener),
  }));
});

afterEach(() => {
  vi.unstubAllGlobals();
});

function Shell(props: Partial<AppShellProps>) {
  return (
    <AppShell
      sidebar={{ brand: <span>Synestia</span>, items }}
      topbar={{ center: <strong>Painel</strong> }}
      {...props}
    >
      <p>Conteúdo</p>
    </AppShell>
  );
}

describe('AppShell', () => {
  it('focuses the skip link first and leads to the main', async () => {
    const user = userEvent.setup();
    render(<Shell />);
    await user.tab();
    const skip = screen.getByRole('link', { name: 'Pular para o conteúdo' });
    expect(document.activeElement).toBe(skip);
    const main = screen.getByRole('main');
    expect(main.id).not.toBe('');
    expect(skip.getAttribute('href')).toBe(`#${main.id}`);
  });

  it('shows the sidebar on wide screens', () => {
    render(<Shell />);
    setCompact(false);
    const nav = screen.getByRole('navigation', { name: 'Principal' });
    expect(nav.closest('aside')?.hasAttribute('inert')).toBe(false);
    expect(screen.queryByRole('button', { name: 'Abrir menu' })).toBeNull();
  });

  it('opens the drawer with the menu button and returns the focus on Escape', async () => {
    const user = userEvent.setup();
    const { container } = render(<Shell mobileNav="drawer" />);
    setCompact(true);
    const button = screen.getByRole('button', { name: 'Abrir menu' });
    const aside = container.querySelector('aside');
    expect(button.getAttribute('aria-expanded')).toBe('false');
    expect(aside?.id).toBeTruthy();
    expect(button.getAttribute('aria-controls')).toBe(aside?.id);
    expect(aside?.hasAttribute('inert')).toBe(true);
    await user.click(button);
    expect(button.getAttribute('aria-expanded')).toBe('true');
    expect(aside?.hasAttribute('inert')).toBe(false);
    expect(document.activeElement).toBe(screen.getByRole('link', { name: 'Início' }));
    await user.keyboard('{Escape}');
    expect(button.getAttribute('aria-expanded')).toBe('false');
    expect(document.activeElement).toBe(button);
  });

  it('uses the bottom navigation on narrow screens', () => {
    const { container } = render(<Shell mobileNav="bottom" />);
    setCompact(true);
    expect(screen.getByRole('navigation', { name: 'Principal' })).not.toBeNull();
    expect(screen.getAllByRole('navigation')).toHaveLength(1);
    expect(container.querySelector('aside')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Abrir menu' })).toBeNull();
    expect(screen.getByRole('link', { name: 'Revisar 3' })).not.toBeNull();
    setCompact(false);
    expect(container.querySelector('aside')).not.toBeNull();
    expect(screen.getAllByRole('navigation')).toHaveLength(1);
  });

  it('reserves the space of the bottom navigation', () => {
    const block = /@media \(max-width: 719\.98px\)\s*\{([\s\S]*)\}/.exec(css)?.[1] ?? '';
    expect(block).toMatch(
      /\.root\[data-mobile-nav='bottom'\] \.main\s*\{[^}]*padding-bottom:\s*calc\(calc\(var\(--space\) \* 14\) \+ env\(safe-area-inset-bottom\)\)/,
    );
  });

  it('hides the navigation and keeps the main', () => {
    render(<Shell hideNavigation />);
    expect(screen.queryByRole('navigation')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Abrir menu' })).toBeNull();
    expect(screen.queryByRole('link', { name: 'Pular para o conteúdo' })).toBeNull();
    expect(screen.getByRole('main').textContent).toContain('Conteúdo');
  });

  it('renders anchors without renderLink', () => {
    render(<Shell />);
    const link = screen.getByRole('link', { name: 'Estudar' });
    expect(link.tagName.toLowerCase()).toBe('a');
    expect(link.getAttribute('href')).toBe('#estudar');
  });

  it('accepts other labels', () => {
    render(<Shell mobileNav="drawer" labels={{ skipToContent: 'Skip', openMenu: 'Menu' }} />);
    setCompact(true);
    expect(screen.getByRole('link', { name: 'Skip' })).not.toBeNull();
    expect(screen.getByRole('button', { name: 'Menu' })).not.toBeNull();
  });

  it('has no axe violations', async () => {
    const { container } = render(<Shell />);
    expect((await axe.run(container, { rules: { 'color-contrast': { enabled: false } } })).violations).toEqual([]);
  });

  it('passes className, style and data attributes to the root', () => {
    render(<Shell className="extra" style={{ marginTop: '4px' }} data-testid="raiz" />);
    const root = screen.getByTestId('raiz');
    expect(root.tagName.toLowerCase()).toBe('div');
    expect(root.className).toMatch('extra');
    expect(root.style.marginTop).toBe('4px');
    expect(root.getAttribute('data-mobile-nav')).toBe('drawer');
  });

  describe('aside', () => {
    const lateral = <p>Lista lateral</p>;

    function asideOf(container: HTMLElement) {
      return container.querySelector<HTMLElement>('aside[aria-label="Passos"]');
    }

    it('aside full ocupa a coluna de 320 px', () => {
      const { container } = render(<Shell aside={lateral} asideLabel="Passos" />);
      expect(asideOf(container)?.textContent).toContain('Lista lateral');
      expect(container.firstElementChild?.getAttribute('data-aside')).toBe('full');
      expect(css).toMatch(/\.aside\s*\{[^}]*width:\s*calc\(var\(--space\) \* 80\)/);
    });

    it('aside rail ocupa 56 px', () => {
      const { container } = render(<Shell aside={lateral} asideMode="rail" asideLabel="Passos" />);
      expect(container.firstElementChild?.getAttribute('data-aside')).toBe('rail');
      expect(asideOf(container)).not.toBeNull();
      expect(css).toMatch(
        /\.root\[data-aside='rail'\] \.aside\s*\{[^}]*width:\s*calc\(var\(--space\) \* 14\)/,
      );
    });

    it('aside hidden não renderiza a região', () => {
      const { container } = render(<Shell aside={lateral} asideMode="hidden" asideLabel="Passos" />);
      expect(asideOf(container)).toBeNull();
      expect(screen.queryByText('Lista lateral')).toBeNull();
    });

    it('aside leva o nome acessível de asideLabel', () => {
      render(<Shell aside={lateral} asideLabel="Passos" />);
      expect(screen.getByRole('complementary', { name: 'Passos' }).textContent).toContain(
        'Lista lateral',
      );
    });

    it('o botão do aside chama onAsideModeChange com rail e depois full', async () => {
      const user = userEvent.setup();
      const onAsideModeChange = vi.fn();
      const { rerender } = render(
        <Shell aside={lateral} asideLabel="Passos" onAsideModeChange={onAsideModeChange} />,
      );
      await user.click(screen.getByRole('button', { name: 'Recolher painel lateral' }));
      expect(onAsideModeChange).toHaveBeenLastCalledWith('rail');
      rerender(
        <Shell
          aside={lateral}
          asideMode="rail"
          asideLabel="Passos"
          onAsideModeChange={onAsideModeChange}
        />,
      );
      await user.click(screen.getByRole('button', { name: 'Expandir painel lateral' }));
      expect(onAsideModeChange).toHaveBeenLastCalledWith('full');
    });

    it('abaixo de 720 px o aside não renderiza', () => {
      const { container } = render(<Shell aside={lateral} asideLabel="Passos" />);
      expect(asideOf(container)).not.toBeNull();
      setCompact(true);
      expect(asideOf(container)).toBeNull();
      setCompact(false);
      expect(asideOf(container)).not.toBeNull();
    });

    it('a topbar fica acima do aside', () => {
      const { container } = render(<Shell aside={lateral} asideLabel="Passos" />);
      const header = screen.getByRole('banner');
      const aside = asideOf(container) as HTMLElement;
      const column = header.parentElement as HTMLElement;
      expect(column.contains(aside)).toBe(true);
      expect(header.contains(aside)).toBe(false);
      expect(aside.parentElement).not.toBe(column);
      expect(header.compareDocumentPosition(aside) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });
  });

  it('o botão de menu da gaveta usa o IconButton com o ícone de menu', () => {
    render(<Shell />);
    setCompact(true);
    const button = screen.getByRole('button', { name: 'Abrir menu' });
    expect(button.querySelector('svg.lucide-menu')).not.toBeNull();
  });

  it('o botão do aside usa os chevrons', () => {
    const { rerender } = render(
      <Shell aside={<p>Lateral</p>} asideMode="full" onAsideModeChange={() => undefined} />,
    );
    const collapse = screen.getByRole('button', { name: 'Recolher painel lateral' });
    expect(collapse.querySelector('svg.lucide-chevron-right')).not.toBeNull();
    rerender(<Shell aside={<p>Lateral</p>} asideMode="rail" onAsideModeChange={() => undefined} />);
    const expand = screen.getByRole('button', { name: 'Expandir painel lateral' });
    expect(expand.querySelector('svg.lucide-chevron-left')).not.toBeNull();
  });
});
