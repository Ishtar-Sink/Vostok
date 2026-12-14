import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { Breadcrumbs } from './breadcrumbs';
import type { BreadcrumbItem, RenderBreadcrumbLink } from './breadcrumbs.types';

afterEach(cleanup);

const items: readonly BreadcrumbItem[] = [
  { id: 'inicio', label: 'Início', href: '#inicio' },
  { id: 'specs', label: 'Specs', href: '#specs' },
  { id: 'spec', label: 'SPEC-117', href: '#spec' },
  { id: 'tarefas', label: 'Tarefas', href: '#tarefas' },
  { id: 'tarefa', label: 'TASK-11' },
];

describe('Breadcrumbs', () => {
  it('renderiza uma lista ordenada dentro de nav com o nome de labels.navigation', () => {
    const { rerender } = render(<Breadcrumbs items={items.slice(0, 2)} />);
    const nav = screen.getByRole('navigation', { name: 'Trilha' });
    expect(nav.querySelector('ol')).not.toBeNull();
    rerender(<Breadcrumbs items={items.slice(0, 2)} labels={{ navigation: 'Caminho' }} />);
    expect(screen.getByRole('navigation', { name: 'Caminho' })).toBeTruthy();
  });

  it('cada elo acima do atual é um link com href', () => {
    render(<Breadcrumbs items={items.slice(0, 3)} />);
    expect(screen.getByRole('link', { name: 'Início' }).getAttribute('href')).toBe('#inicio');
    expect(screen.getByRole('link', { name: 'Specs' }).getAttribute('href')).toBe('#specs');
  });

  it('o último item leva aria-current page e não é link', () => {
    render(<Breadcrumbs items={items.slice(0, 3)} />);
    const atual = screen.getByText('SPEC-117');
    expect(atual.getAttribute('aria-current')).toBe('page');
    expect(screen.queryByRole('link', { name: 'SPEC-117' })).toBeNull();
  });

  it('item sem href vira texto', () => {
    render(<Breadcrumbs items={[{ id: 'a', label: 'Sem destino' }, { id: 'b', label: 'Atual' }]} />);
    expect(screen.getByText('Sem destino')).toBeTruthy();
    expect(screen.queryAllByRole('link')).toHaveLength(0);
  });

  it('com até maxItems itens não há botão de mais', () => {
    render(<Breadcrumbs items={items.slice(0, 4)} />);
    expect(screen.queryByRole('button')).toBeNull();
    expect(screen.getAllByRole('listitem')).toHaveLength(4);
  });

  it('com cinco itens e maxItems 4 o primeiro e os dois últimos ficam e os do meio vão para o botão Mais níveis', () => {
    render(<Breadcrumbs items={items} maxItems={4} />);
    expect(screen.getByRole('link', { name: 'Início' })).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Tarefas' })).toBeTruthy();
    expect(screen.getByText('TASK-11')).toBeTruthy();
    expect(screen.queryByRole('link', { name: 'Specs' })).toBeNull();
    expect(screen.queryByRole('link', { name: 'SPEC-117' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Mais níveis' })).toBeTruthy();
  });

  it('o botão abre a lista dos elos do meio com aria-expanded true e Escape a fecha devolvendo o foco ao botão', async () => {
    const user = userEvent.setup();
    render(<Breadcrumbs items={items} maxItems={4} />);
    const botao = screen.getByRole('button', { name: 'Mais níveis' });
    expect(botao.getAttribute('aria-expanded')).toBe('false');
    await user.click(botao);
    expect(botao.getAttribute('aria-expanded')).toBe('true');
    const lista = document.getElementById(botao.getAttribute('aria-controls') ?? '') as HTMLElement;
    expect(within(lista).getAllByRole('link').map((a) => a.textContent)).toEqual(['Specs', 'SPEC-117']);
    within(lista).getByRole('link', { name: 'Specs' }).focus();
    await user.keyboard('{Escape}');
    expect(botao.getAttribute('aria-expanded')).toBe('false');
    expect(document.activeElement).toBe(botao);
    expect(screen.queryByRole('link', { name: 'Specs' })).toBeNull();
  });

  it('renderLink desenha cada elo', () => {
    const renderLink: RenderBreadcrumbLink = (item, props) => (
      <a href={`/r/${item.id}`} data-custom="sim" className={props.className}>
        {props.children}
      </a>
    );
    render(<Breadcrumbs items={items.slice(0, 3)} renderLink={renderLink} />);
    const link = screen.getByRole('link', { name: 'Specs' });
    expect(link.getAttribute('href')).toBe('/r/specs');
    expect(link.getAttribute('data-custom')).toBe('sim');
  });

  it('adornment aparece ao lado do rótulo', () => {
    render(
      <Breadcrumbs
        items={[{ id: 'a', label: 'Início', href: '#a', adornment: <i data-testid="ornamento" /> }, { id: 'b', label: 'Atual' }]}
      />,
    );
    const link = screen.getByRole('link', { name: 'Início' });
    expect(within(link).getByTestId('ornamento')).toBeTruthy();
  });

  it('com keepFirst falso e maxItems 2 ficam só os dois últimos e o resto vai para o botão Mais níveis, sem separador antes dele', async () => {
    const user = userEvent.setup();
    render(<Breadcrumbs items={items} keepFirst={false} maxItems={2} />);
    expect(screen.queryByRole('link', { name: 'Início' })).toBeNull();
    expect(screen.queryByRole('link', { name: 'Specs' })).toBeNull();
    expect(screen.getByRole('link', { name: 'Tarefas' })).toBeTruthy();
    expect(screen.getByText('TASK-11')).toBeTruthy();
    const botao = screen.getByRole('button', { name: 'Mais níveis' });
    expect(botao.closest('li')?.querySelector('[aria-hidden="true"]')).toBeNull();
    await user.click(botao);
    const lista = document.getElementById(botao.getAttribute('aria-controls') ?? '');
    expect(Array.from(lista?.querySelectorAll('a') ?? []).map((link) => link.textContent)).toEqual(['Início', 'Specs', 'SPEC-117']);
  });

  it('com keepFirst falso e até maxItems itens mostra todos, sem botão', () => {
    render(<Breadcrumbs items={items.slice(0, 2)} keepFirst={false} maxItems={2} />);
    expect(screen.queryByRole('button')).toBeNull();
    expect(screen.getAllByRole('listitem')).toHaveLength(2);
  });

  it('sem violação de axe', async () => {
    const { container } = render(<Breadcrumbs items={items} maxItems={4} />);
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
