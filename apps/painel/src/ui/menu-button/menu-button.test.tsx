import { fireEvent, render, screen, cleanup } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { createRef } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { MenuButton } from './menu-button';
import type { MenuItem } from './menu-button';

function setup(extra: Partial<Parameters<typeof MenuButton>[0]> = {}) {
  const onEdit = vi.fn();
  const onDelete = vi.fn();
  const items: MenuItem[] = [
    { id: 'edit', label: 'Editar', onSelect: onEdit },
    { id: 'delete', label: 'Excluir', tone: 'danger', onSelect: onDelete },
    { id: 'docs', label: 'Documentação', href: '/docs' },
  ];
  const user = userEvent.setup();
  const view = render(<MenuButton label="Ações" trigger="Ações" items={items} {...extra} />);
  return { user, onEdit, onDelete, ...view };
}

async function open(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByRole('button', { name: 'Ações' }));
}

afterEach(cleanup);

describe('MenuButton', () => {
  it('abre o menu e foca o primeiro item', async () => {
    const { user } = setup();
    await open(user);
    expect(screen.getByRole('menu', { name: 'Ações' })).not.toBeNull();
    expect(document.activeElement).toBe(screen.getByRole('menuitem', { name: 'Editar' }));
  });

  it('aria-expanded e aria-haspopup', async () => {
    const { user } = setup();
    const button = screen.getByRole('button', { name: 'Ações' });
    expect(button.getAttribute('aria-expanded')).toBe('false');
    expect(button.getAttribute('aria-haspopup')).toBe('menu');
    await open(user);
    expect(button.getAttribute('aria-expanded')).toBe('true');
  });

  it('setas, Home e End percorrem os itens com volta', async () => {
    const { user } = setup();
    await open(user);
    const names = ['Editar', 'Excluir', 'Documentação'];
    const focused = () => (document.activeElement as HTMLElement).textContent;
    await user.keyboard('{ArrowDown}');
    expect(focused()).toBe(names[1]);
    await user.keyboard('{ArrowDown}{ArrowDown}');
    expect(focused()).toBe(names[0]);
    await user.keyboard('{ArrowUp}');
    expect(focused()).toBe(names[2]);
    await user.keyboard('{Home}');
    expect(focused()).toBe(names[0]);
    await user.keyboard('{End}');
    expect(focused()).toBe(names[2]);
  });

  it('Esc fecha e devolve o foco ao botão', async () => {
    const { user } = setup();
    await open(user);
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('menu')).toBeNull();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Ações' }));
  });

  it('Enter escolhe o item, chama onSelect uma vez e devolve o foco', async () => {
    const { user, onEdit } = setup();
    await open(user);
    await user.keyboard('{Enter}');
    expect(onEdit).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('menu')).toBeNull();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Ações' }));
  });

  it('Tab fecha o menu', async () => {
    const { user } = setup();
    await open(user);
    await user.tab();
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('clique fora fecha', async () => {
    const { user } = setup();
    await open(user);
    fireEvent.pointerDown(document.body);
    expect(screen.queryByRole('menu')).toBeNull();
  });

  it('item com href é um link com role menuitem', async () => {
    const { user } = setup();
    await open(user);
    const link = screen.getByRole('menuitem', { name: 'Documentação' });
    expect(link.tagName).toBe('A');
    expect(link.getAttribute('href')).toBe('/docs');
  });

  it('item danger leva data-tone danger', async () => {
    const { user } = setup();
    await open(user);
    expect(screen.getByRole('menuitem', { name: 'Excluir' }).getAttribute('data-tone')).toBe(
      'danger',
    );
    expect(screen.getByRole('menuitem', { name: 'Editar' }).getAttribute('data-tone')).toBeNull();
  });

  it('sem label, o botão é nomeado pelo conteúdo e o menu por menuLabel', async () => {
    const { user } = setup({ label: undefined, menuLabel: 'Menu da linha', trigger: 'Mais' });
    await user.click(screen.getByRole('button', { name: 'Mais' }));
    expect(screen.getByRole('menu', { name: 'Menu da linha' })).not.toBeNull();
  });

  it('menuClassName só vai ao menu aberto', async () => {
    const { user } = setup({ menuClassName: 'meu-menu' });
    expect(document.querySelector('.meu-menu')).toBeNull();
    await open(user);
    expect(screen.getByRole('menu').classList.contains('meu-menu')).toBe(true);
  });

  it('repassa className, atributos e ref à raiz', () => {
    const ref = createRef<HTMLDivElement>();
    const { container } = setup({ className: 'extra', 'data-teste': 'x', ref } as never);
    const root = container.firstElementChild as HTMLElement;
    expect(root.classList.contains('extra')).toBe(true);
    expect(root.getAttribute('data-teste')).toBe('x');
    expect(ref.current).toBe(root);
  });

  it('passa no axe com o menu aberto', async () => {
    const { user, container } = setup();
    await open(user);
    const { violations } = await axe.run(container);
    expect(violations).toEqual([]);
  });
});
