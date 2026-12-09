import { afterEach, beforeEach, beforeAll, describe, expect, it, vi } from 'vitest';
import axe from 'axe-core';
import css from './bottom-sheet.module.css?raw';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createRef, useState } from 'react';
import { BottomSheet } from './bottom-sheet';
import type { BottomSheetProps } from './bottom-sheet.types';

afterEach(cleanup);

async function violacoes(container: HTMLElement) {
  const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
  return resultado.violations.map((violacao) => violacao.id);
}

const showModal = vi.fn(function (this: HTMLDialogElement) {
  this.setAttribute('open', '');
});
const close = vi.fn(function (this: HTMLDialogElement) {
  this.removeAttribute('open');
});

beforeAll(() => {
  HTMLDialogElement.prototype.showModal = showModal;
  HTMLDialogElement.prototype.close = close;
});

function Harness(props: Partial<Omit<BottomSheetProps, 'open'>> & { initialOpen?: boolean }) {
  const [open, setOpen] = useState(props.initialOpen ?? false);
  return (
    <>
      <button
        type="button"
        onClick={() => {
          setOpen(true);
        }}
      >
        Abrir
      </button>
      <button
        type="button"
        onClick={() => {
          setOpen(false);
        }}
      >
        Fechar por fora
      </button>
      <BottomSheet
        title="Questões"
        description="Escolha uma questão"
        footer={<button type="button">Entregar</button>}
        {...props}
        open={open}
        onClose={() => {
          props.onClose?.();
          setOpen(false);
        }}
      >
        <button type="button">Um</button>
        <button type="button">Dois</button>
      </BottomSheet>
    </>
  );
}

async function openIt() {
  const user = userEvent.setup();
  await user.click(screen.getByRole('button', { name: 'Abrir' }));
  return user;
}

describe('BottomSheet', () => {
  beforeEach(() => {
    showModal.mockClear();
    close.mockClear();
  });

  it('abre com o showModal nativo e nomeia o diálogo pelo título', async () => {
    render(<Harness />);
    await openIt();
    const dialog = screen.getByRole('dialog', { name: 'Questões' });
    expect(dialog.tagName).toBe('DIALOG');
    expect(showModal).toHaveBeenCalled();
    const descId = dialog.getAttribute('aria-describedby');
    expect(descId && document.getElementById(descId)?.textContent).toBe('Escolha uma questão');
  });

  it('fecha no Esc, no fundo e no botão de fechar', async () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} />);
    await openIt();
    fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }));
    expect(onClose).toHaveBeenCalledTimes(1);
    const user = await openIt();
    await user.click(screen.getByRole('dialog'));
    expect(onClose).toHaveBeenCalledTimes(2);
    await user.click(screen.getByRole('button', { name: 'Abrir' }));
    await user.click(screen.getByRole('button', { name: 'Fechar' }));
    expect(onClose).toHaveBeenCalledTimes(3);
  });

  it('devolve o foco a quem abriu', async () => {
    render(<Harness />);
    const user = await openIt();
    await user.click(screen.getByRole('button', { name: 'Fechar' }));
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Abrir' }));
  });

  it('prende o Tab dentro da gaveta', async () => {
    render(<Harness />);
    const user = await openIt();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Um' }));
    screen.getByRole('button', { name: 'Entregar' }).focus();
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Fechar' }));
    await user.tab({ shift: true });
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Entregar' }));
  });

  it('fecha quando open vira false por fora', async () => {
    render(<Harness />);
    const user = await openIt();
    await user.click(screen.getByRole('button', { name: 'Fechar por fora' }));
    expect(close).toHaveBeenCalled();
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Abrir' }));
  });

  it('usa Fechar por padrão e aceita outro rótulo', async () => {
    render(<Harness labels={{ close: 'Close' }} />);
    await openIt();
    expect(screen.getByRole('button', { name: 'Close' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Fechar' })).toBeNull();
  });

  it('mantém o rodapé fora do corpo rolável', async () => {
    render(<Harness />);
    await openIt();
    const footer = screen.getByRole('button', { name: 'Entregar' });
    expect(footer.closest('[class*="body"]')).toBeNull();
    expect(screen.getByRole('button', { name: 'Um' }).closest('[class*="body"]')).not.toBeNull();
  });

  it('aplica a classe da posição', () => {
    for (const [placement, expected] of [
      ['bottom', 'bottom'],
      ['side', 'side'],
      [undefined, 'auto'],
    ] as const) {
      const { unmount } = render(<Harness placement={placement} initialOpen />);
      expect(screen.getByRole('dialog').className).toContain(expected);
      unmount();
    }
  });

  it('vai para o lado a partir de 720 px no modo auto', () => {
    const media = css.slice(css.indexOf('@media (min-width: 720px)'));
    expect(css).toContain('@media (min-width: 720px)');
    expect(media).toMatch(/\.auto\s*\{[^}]*inset-inline-end:\s*0/);
    const outside = css.slice(0, css.indexOf('@media (min-width: 720px)'));
    expect(outside).toMatch(/\.bottom,\s*\.auto\s*\{[^}]*max-height:\s*85dvh/);
  });

  it('respeita a área segura embaixo', () => {
    expect(css).toContain('env(safe-area-inset-bottom)');
  });

  it('mantém o botão de fechar com pelo menos 44 px', () => {
    const block = /\.close\s*\{([^}]*)\}/.exec(css)?.[1] ?? '';
    expect(block).toContain('min-width: calc(var(--space) * 11)');
    expect(block).toContain('min-height: calc(var(--space) * 11)');
  });

  it('entra com tokens de movimento e aparece de uma vez com movimento reduzido', () => {
    expect(css).toContain('var(--motion-base)');
    expect(css).toContain('var(--motion-ease-enter)');
    expect(css).toMatch(/@media \(prefers-reduced-motion: reduce\)\s*\{[^}]*animation:\s*none/);
  });

  it('não tem violação de acessibilidade no axe', async () => {
    const { container } = render(<Harness initialOpen />);
    expect(await violacoes(container)).toEqual([]);
  });

  it('repassa className, style, atributos data e ref ao diálogo', () => {
    const ref = createRef<HTMLDialogElement>();
    render(<Harness initialOpen className="extra" style={{ color: 'red' }} data-x="1" ref={ref} />);
    const dialog = screen.getByRole('dialog');
    expect(dialog.className).toContain('extra');
    expect(dialog.style.color).toBe('red');
    expect(dialog.getAttribute('data-x')).toBe('1');
    expect(ref.current).toBe(dialog);
  });
});
