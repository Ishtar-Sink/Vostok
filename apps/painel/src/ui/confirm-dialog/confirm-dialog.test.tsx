import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import axe from 'axe-core';
import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState, type ComponentProps } from 'react';
import { ConfirmDialog } from './confirm-dialog';

afterEach(cleanup);

async function violacoes(container: HTMLElement) {
  const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
  return resultado.violations.map((violacao) => violacao.id);
}

beforeAll(() => {
  HTMLDialogElement.prototype.showModal = vi.fn(function (this: HTMLDialogElement) {
    this.setAttribute('open', '');
  });
  HTMLDialogElement.prototype.close = vi.fn(function (this: HTMLDialogElement) {
    this.removeAttribute('open');
  });
});

function Harness({
  onConfirm = () => undefined,
  ...props
}: { onConfirm?: () => void } & Partial<ComponentProps<typeof ConfirmDialog>>) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        onClick={() => {
          setOpen(true);
        }}
      >
        Excluir
      </button>
      <ConfirmDialog
        open={open}
        title="Excluir item?"
        description="Isto não pode ser desfeito."
        onConfirm={onConfirm}
        onCancel={() => {
          setOpen(false);
        }}
        {...props}
      />
    </>
  );
}

describe('ConfirmDialog', () => {
  it('não tem violação de acessibilidade no axe', async () => {
    const user = userEvent.setup();
    const { container } = render(<Harness />);
    await user.click(screen.getByRole('button', { name: 'Excluir' }));
    expect(screen.getByRole('alertdialog')).toBeTruthy();
    expect(await violacoes(container)).toEqual([]);
  });

  it('prende o foco e fecha no Esc', async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.click(screen.getByRole('button', { name: 'Excluir' }));
    const cancel = screen.getByRole('button', { name: 'Cancelar' });
    const confirm = screen.getByRole('button', { name: 'Confirmar' });
    expect(document.activeElement).toBe(cancel);
    await user.tab();
    expect(document.activeElement).toBe(confirm);
    await user.tab();
    expect(document.activeElement).toBe(cancel);
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('alertdialog')).toBeNull();
  });

  it('devolve o foco a quem abriu', async () => {
    const user = userEvent.setup();
    render(<Harness />);
    const trigger = screen.getByRole('button', { name: 'Excluir' });
    await user.click(trigger);
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));
    expect(document.activeElement).toBe(trigger);
  });

  it('chama onConfirm', async () => {
    const user = userEvent.setup();
    const onConfirm = vi.fn();
    render(<Harness onConfirm={onConfirm} />);
    await user.click(screen.getByRole('button', { name: 'Excluir' }));
    await user.click(screen.getByRole('button', { name: 'Confirmar' }));
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });

  it('é feito sobre o Dialog, com as ações depois da descrição', async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.click(screen.getByRole('button', { name: 'Excluir' }));
    const dialog = screen.getByRole('alertdialog');
    expect(dialog.querySelector('[data-dialog-body]')?.textContent).toContain('Isto não pode ser desfeito.');
    const actions = dialog.querySelector('[data-dialog-actions]');
    expect(actions?.contains(screen.getByRole('button', { name: 'Cancelar' }))).toBe(true);
    expect(actions?.contains(screen.getByRole('button', { name: 'Confirmar' }))).toBe(true);
  });

  it('usa Confirmar e Cancelar por padrão', async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.click(screen.getByRole('button', { name: 'Excluir' }));
    expect(screen.getByRole('button', { name: 'Confirmar' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Cancelar' })).toBeTruthy();
  });

  it('aceita rótulos trocados', async () => {
    const user = userEvent.setup();
    render(<Harness confirmLabel="Excluir" cancelLabel="Voltar" />);
    await user.click(screen.getByRole('button', { name: 'Excluir' }));
    const dialog = screen.getByRole('alertdialog');
    expect(within(dialog).getByRole('button', { name: 'Voltar' })).toBeTruthy();
    expect(within(dialog).getByRole('button', { name: 'Excluir' })).toBeTruthy();
  });

  it('confirma pelo teclado', async () => {
    const user = userEvent.setup();
    const onConfirm = vi.fn();
    render(<Harness onConfirm={onConfirm} />);
    await user.click(screen.getByRole('button', { name: 'Excluir' }));
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Confirmar' }));
    await user.keyboard('{Enter}');
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });

  it('repassa className, style e atributos data ao diálogo', async () => {
    const user = userEvent.setup();
    render(<Harness className="extra" style={{ marginTop: '4px' }} data-testid="raiz" />);
    await user.click(screen.getByRole('button', { name: 'Excluir' }));
    const root = screen.getByTestId('raiz');
    expect(root.tagName).toBe('DIALOG');
    expect(root.className).toContain('extra');
    expect(root.style.marginTop).toBe('4px');
  });
});
