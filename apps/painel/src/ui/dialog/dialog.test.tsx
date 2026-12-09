import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import axe from 'axe-core';
import css from './dialog.module.css?raw';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createRef, useState, type ReactNode } from 'react';
import { Button } from '../button/button';
import { Dialog, type DialogProps } from './dialog';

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

function Harness({
  body,
  ...props
}: Partial<Omit<DialogProps, 'open' | 'children'>> & { body?: ReactNode }) {
  const [open, setOpen] = useState(false);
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
      <Dialog
        title="Registrar?"
        onClose={() => {
          props.onClose?.();
          setOpen(false);
        }}
        actions={
          <>
            <Button>Cancelar</Button>
            <Button variant="primary">Registrar</Button>
          </>
        }
        {...props}
        open={open}
      >
        {body ?? <input aria-label="Campo" />}
      </Dialog>
    </>
  );
}

async function openIt() {
  const user = userEvent.setup();
  await user.click(screen.getByRole('button', { name: 'Abrir' }));
  return user;
}

describe('Dialog', () => {
  it('mostra o título, o corpo e as ações', async () => {
    render(<Harness />);
    await openIt();
    const dialog = screen.getByRole('dialog', { name: 'Registrar?' });
    const body = dialog.querySelector('[data-dialog-body]');
    const actions = dialog.querySelector('[data-dialog-actions]');
    expect(body?.contains(screen.getByLabelText('Campo'))).toBe(true);
    expect(actions?.contains(screen.getByRole('button', { name: 'Registrar' }))).toBe(true);
    expect(body?.compareDocumentPosition(actions as Node)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });

  it('foca o elemento com data-autofocus ou o primeiro focável', async () => {
    const first = render(<Harness body={<input aria-label="Um" />} />);
    await openIt();
    expect(document.activeElement).toBe(screen.getByLabelText('Um'));
    first.unmount();
    render(<Harness body={<input aria-label="Dois" data-autofocus="" />} />);
    await openIt();
    expect(document.activeElement).toBe(screen.getByLabelText('Dois'));
  });

  it('manda o Esc para onClose sem fechar sozinho', async () => {
    const onClose = vi.fn();
    render(<Harness onClose={onClose} />);
    await openIt();
    const dialog = screen.getByRole('dialog');
    const notPrevented = fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(notPrevented).toBe(false);
    expect(onClose).toHaveBeenCalledTimes(1);
    const cancelEvent = new Event('cancel', { cancelable: true });
    dialog.dispatchEvent(cancelEvent);
    expect(cancelEvent.defaultPrevented).toBe(true);
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('prende o Tab dentro do diálogo', async () => {
    render(<Harness />);
    const user = await openIt();
    const field = screen.getByLabelText('Campo');
    expect(document.activeElement).toBe(field);
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Cancelar' }));
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Registrar' }));
    await user.tab();
    expect(document.activeElement).toBe(field);
    await user.tab({ shift: true });
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Registrar' }));
  });

  it('devolve o foco a quem abriu ao fechar', async () => {
    render(<Harness />);
    const user = await openIt();
    await user.keyboard('{Escape}');
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Abrir' }));
  });

  it('usa alertdialog com o corpo como descrição', async () => {
    const view = render(<Harness role="alertdialog" body={<p>Texto</p>} />);
    await openIt();
    const dialog = screen.getByRole('alertdialog');
    const bodyId = dialog.querySelector('[data-dialog-body]')?.id;
    expect(bodyId).toBeTruthy();
    expect(dialog.getAttribute('aria-describedby')).toBe(bodyId);
    view.unmount();
    render(<Harness role="alertdialog" aria-describedby="x" body={<p id="x">Texto</p>} />);
    await openIt();
    expect(screen.getByRole('alertdialog').getAttribute('aria-describedby')).toBe('x');
  });

  it('fecha no clique no fundo só quando pedido', async () => {
    const onClose = vi.fn();
    const view = render(<Harness closeOnBackdrop onClose={onClose} body={<p>Corpo</p>} />);
    await openIt();
    fireEvent.click(screen.getByText('Corpo'));
    expect(onClose).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('dialog'));
    expect(onClose).toHaveBeenCalledTimes(1);
    view.unmount();
    const other = vi.fn();
    render(<Harness onClose={other} body={<p>Corpo</p>} />);
    await openIt();
    fireEvent.click(screen.getByRole('dialog'));
    expect(other).not.toHaveBeenCalled();
  });

  it('envia um formulário do corpo por um botão das ações', async () => {
    const spy = vi.fn((event: { preventDefault: () => void }) => {
      event.preventDefault();
    });
    render(
      <Harness
        body={
          <form id="f" onSubmit={spy}>
            <input aria-label="Nome" />
          </form>
        }
        actions={
          <Button type="submit" form="f">
            Enviar
          </Button>
        }
      />,
    );
    const user = await openIt();
    await user.click(screen.getByRole('button', { name: 'Enviar' }));
    expect(spy).toHaveBeenCalledTimes(1);
  });

  it('aplica o tamanho largo', async () => {
    render(<Harness size="wide" />);
    await openIt();
    expect(screen.getByRole('dialog').className).toMatch(/wide/);
  });

  it('tem o espaçamento do protótipo', () => {
    const block = (name: string) => new RegExp(`\\.${name}\\s*\\{([^}]*)\\}`).exec(css)?.[1] ?? '';
    expect(block('inner')).toContain('padding: var(--s6)');
    expect(block('actions')).toContain('margin-top: var(--s4)');
    expect(block('actions')).toContain('justify-content: flex-end');
    expect(block('title')).toContain('margin: 0 0 var(--s2)');
    expect(block('root')).toContain('calc(var(--space) * 120)');
    expect(block('wide')).toContain('calc(var(--space) * 140)');
  });

  it('abre com o showModal nativo', async () => {
    render(<Harness />);
    await openIt();
    expect(screen.getByRole('dialog').tagName).toBe('DIALOG');
    expect(showModal).toHaveBeenCalled();
  });

  it('fecha o diálogo nativo ao desmontar', async () => {
    render(<Harness />);
    const user = await openIt();
    await user.keyboard('{Escape}');
    expect(close).toHaveBeenCalled();
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('repassa className, style e atributos data ao diálogo', async () => {
    render(<Harness className="extra" style={{ marginTop: '4px' }} data-testid="raiz" />);
    await openIt();
    const root = screen.getByTestId('raiz');
    expect(root.tagName).toBe('DIALOG');
    expect(root.className).toContain('extra');
    expect(root.style.marginTop).toBe('4px');
  });

  it('repassa a ref ao elemento dialog', async () => {
    const ref = createRef<HTMLDialogElement>();
    render(<Harness ref={ref} />);
    await openIt();
    expect(ref.current).toBe(screen.getByRole('dialog'));
  });

  it('não tem violação de acessibilidade no axe', async () => {
    const { container } = render(<Harness />);
    await openIt();
    expect(await violacoes(container)).toEqual([]);
  });
});
