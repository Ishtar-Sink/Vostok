import { createRef, useState } from 'react';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Popover } from './popover';
import type { PopoverProps } from './popover.types';

type HarnessProps = Partial<PopoverProps> & { onParentKey?: () => void; withAnchor?: boolean };

function Harness({ onParentKey, withAnchor = true, onClose = () => undefined, ...props }: HarnessProps) {
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null);
  return (
    <div>
      <button type="button" ref={setAnchor}>
        Âncora
      </button>
      <div onKeyDown={onParentKey}>
        <Popover open label="Detalhes" onClose={onClose} anchor={withAnchor ? anchor : null} {...props}>
          <button type="button">Primeiro</button>
          <button type="button">Segundo</button>
        </Popover>
      </div>
    </div>
  );
}

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('Popover', () => {
  it('não renderiza fechado', () => {
    render(<Popover open={false} label="Detalhes" onClose={() => undefined} />);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('abre como diálogo não modal com o nome acessível', () => {
    render(<Popover open label="Detalhes" onClose={() => undefined} />);
    const dialog = screen.getByRole('dialog', { name: 'Detalhes' });
    expect(dialog.getAttribute('aria-modal')).toBe('false');
  });

  it('com âncora, vai para o body', () => {
    render(<Harness />);
    expect(document.body.querySelector('[role=dialog]')?.parentElement).toBe(document.body);
  });

  it('sem âncora, fica no lugar', () => {
    const { container } = render(<Harness withAnchor={false} />);
    expect(container.contains(screen.getByRole('dialog'))).toBe(true);
  });

  it('Esc com o foco na caixa fecha e não sobe', async () => {
    const onClose = vi.fn();
    const onParentKey = vi.fn();
    const user = userEvent.setup();
    render(<Harness onClose={onClose} onParentKey={onParentKey} />);
    screen.getByRole('button', { name: 'Primeiro' }).focus();
    await user.keyboard('{Escape}');
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(onParentKey).toHaveBeenCalledTimes(0);
  });

  it('Esc com o foco na âncora fecha e o foco fica nela', async () => {
    const onClose = vi.fn();
    const user = userEvent.setup();
    render(<Harness onClose={onClose} />);
    const anchor = screen.getByRole('button', { name: 'Âncora' });
    anchor.focus();
    await user.keyboard('{Escape}');
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(document.activeElement).toBe(anchor);
  });

  it('clique fora fecha, clique dentro e na âncora não', () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} />);
    fireEvent.mouseDown(document.body);
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.mouseDown(screen.getByRole('button', { name: 'Primeiro' }));
    fireEvent.mouseDown(screen.getByRole('button', { name: 'Âncora' }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('closeOnOutside falso ignora o clique fora', () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} closeOnOutside={false} />);
    fireEvent.mouseDown(document.body);
    expect(onClose).toHaveBeenCalledTimes(0);
  });

  it('rolagem só fecha com closeOnScroll', () => {
    const withScroll = vi.fn();
    const { unmount } = render(<Harness onClose={withScroll} closeOnScroll />);
    fireEvent.scroll(window);
    expect(withScroll).toHaveBeenCalledTimes(1);
    unmount();
    const withoutScroll = vi.fn();
    render(<Harness onClose={withoutScroll} />);
    fireEvent.scroll(window);
    expect(withoutScroll).toHaveBeenCalledTimes(0);
  });

  it('não some sozinha', () => {
    vi.useFakeTimers();
    const onClose = vi.fn();
    render(<Harness onClose={onClose} />);
    vi.advanceTimersByTime(60000);
    expect(screen.getByRole('dialog')).toBeTruthy();
    expect(onClose).toHaveBeenCalledTimes(0);
  });

  it('aceita o ponteiro por cima', async () => {
    const onMouseEnter = vi.fn();
    const user = userEvent.setup();
    render(<Harness onMouseEnter={onMouseEnter} />);
    await user.hover(screen.getByRole('dialog'));
    expect(onMouseEnter).toHaveBeenCalled();
    expect(screen.getByRole('dialog')).toBeTruthy();
  });

  it('Tab percorre os botões da caixa', async () => {
    const user = userEvent.setup();
    render(<Popover open label="Detalhes" onClose={() => undefined}><button type="button">Primeiro</button><button type="button">Segundo</button></Popover>);
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Primeiro' }));
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Segundo' }));
  });

  it('repassa className, atributos e ref', () => {
    const ref = createRef<HTMLDivElement>();
    render(<Popover open label="Detalhes" onClose={() => undefined} className="extra" data-testid="caixa" ref={ref} />);
    const dialog = screen.getByTestId('caixa');
    expect(dialog.className).toContain('extra');
    expect(ref.current).toBe(dialog);
  });

  it('não tem violações de axe', async () => {
    const { container } = render(
      <Popover open label="Detalhes" onClose={() => undefined}>
        <button type="button">Fechar</button>
      </Popover>,
    );
    const { violations } = await axe.run(container);
    expect(violations).toEqual([]);
  });
});
