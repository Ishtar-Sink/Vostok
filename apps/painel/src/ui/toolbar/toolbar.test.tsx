import { render, screen, cleanup } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Toolbar } from './toolbar';
import type { ToolbarProps } from './toolbar';

function Harness({
  onSearchChange,
  ...props
}: Partial<ToolbarProps> & { onSearchChange?: (value: string) => void }) {
  const [value, setValue] = useState('');
  return (
    <Toolbar
      {...props}
      searchValue={value}
      onSearchChange={(next) => {
        setValue(next);
        onSearchChange?.(next);
      }}
    />
  );
}

afterEach(cleanup);

describe('Toolbar', () => {
  it('a região de busca tem um campo de busca com o rótulo padrão Buscar', () => {
    render(<Harness />);
    const region = screen.getByRole('search');
    expect(region.contains(screen.getByRole('searchbox', { name: 'Buscar' }))).toBe(true);
  });

  it('searchLabel e searchPlaceholder mudam o rótulo e o exemplo', () => {
    render(<Harness searchLabel="Procurar spec" searchPlaceholder="SPEC-117" />);
    const field = screen.getByRole('searchbox', { name: 'Procurar spec' });
    expect(field.getAttribute('placeholder')).toBe('SPEC-117');
  });

  it('digitar chama onSearchChange com o texto, uma vez por tecla', async () => {
    const user = userEvent.setup();
    const onSearchChange = vi.fn();
    render(<Harness onSearchChange={onSearchChange} />);
    await user.type(screen.getByRole('searchbox'), 'ab');
    expect(onSearchChange.mock.calls).toEqual([['a'], ['ab']]);
  });

  it('mostra filtros e filhos só quando vêm', () => {
    const { container, rerender } = render(<Harness />);
    expect(container.querySelectorAll('[class*=filters]').length).toBe(0);
    expect(container.querySelectorAll('[class*=trailing]').length).toBe(0);
    rerender(
      <Toolbar searchValue="" onSearchChange={() => undefined} filters={<span>Filtro X</span>}>
        <span>Visões</span>
      </Toolbar>,
    );
    expect(screen.getByText('Filtro X')).not.toBeNull();
    expect(screen.getByText('Visões')).not.toBeNull();
  });

  it('Tab vai da busca ao primeiro filtro', async () => {
    const user = userEvent.setup();
    render(<Harness filters={<button type="button">Status</button>} />);
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('searchbox'));
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Status' }));
  });

  it('repassa className e atributos', () => {
    const { container } = render(<Harness className="extra" data-teste="x" />);
    const root = container.firstElementChild as HTMLElement;
    expect(root.classList.contains('extra')).toBe(true);
    expect(root.getAttribute('data-teste')).toBe('x');
  });

  it('passa no axe', async () => {
    const { container } = render(<Harness filters={<button type="button">Status</button>} />);
    const { violations } = await axe.run(container);
    expect(violations).toEqual([]);
  });
});
