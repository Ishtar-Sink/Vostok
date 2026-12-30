import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { blockOf } from '../../theme/css-blocks';
import styles from './confirm-popover.module.css';
import popoverCss from './confirm-popover.module.css?raw';
import { ConfirmPopover, type ConfirmPopoverProps } from './confirm-popover';

afterEach(cleanup);

const parentKeyDown = vi.fn();
const onConfirm = vi.fn();
const onCancel = vi.fn();

function Harness(props: Partial<ConfirmPopoverProps>) {
  return (
    <div onKeyDown={parentKeyDown}>
      <ConfirmPopover
        open
        title="Recusar a evidência"
        description="O motivo é obrigatório: é o que o agente vai corrigir."
        fieldLabel="Motivo da recusa"
        placeholder="O que está errado ou falta"
        confirmLabel="Recusar"
        onConfirm={onConfirm}
        onCancel={onCancel}
        {...props}
      />
    </div>
  );
}

function field() {
  return screen.getByRole('textbox', { name: 'Motivo da recusa' });
}

afterEach(() => {
  parentKeyDown.mockClear();
  onConfirm.mockClear();
  onCancel.mockClear();
});

describe('ConfirmPopover', () => {
  it('não renderiza fechado', () => {
    render(<Harness open={false} />);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('abre com o título, a explicação e o foco no campo', () => {
    render(<Harness />);
    const dialog = screen.getByRole('dialog', { name: 'Recusar a evidência' });
    const describedBy = dialog.getAttribute('aria-describedby') ?? '';
    expect(document.getElementById(describedBy)?.textContent).toBe(
      'O motivo é obrigatório: é o que o agente vai corrigir.',
    );
    expect(document.activeElement).toBe(field());
  });

  it('confirma com o texto sem espaços nas pontas', () => {
    render(<Harness />);
    fireEvent.input(field(), { target: { value: '  falta o total  ' } });
    fireEvent.click(screen.getByRole('button', { name: 'Recusar' }));
    expect(onConfirm).toHaveBeenCalledWith('falta o total');
  });

  it('aceita confirmar vazio quando o texto é opcional', () => {
    render(<Harness />);
    fireEvent.click(screen.getByRole('button', { name: 'Recusar' }));
    expect(onConfirm).toHaveBeenCalledWith('');
  });

  it('recusa confirmar vazio quando o texto é obrigatório', () => {
    render(<Harness required />);
    fireEvent.click(screen.getByRole('button', { name: 'Recusar' }));
    expect(onConfirm).not.toHaveBeenCalled();
    expect(field().getAttribute('aria-invalid')).toBe('true');
    expect(screen.getByRole('alert').textContent).toBe('Obrigatório');
    expect(document.activeElement).toBe(field());
    fireEvent.input(field(), { target: { value: 'x' } });
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('cancela pelo botão e pelo Esc sem fechar o que está atrás', () => {
    render(<Harness />);
    fireEvent.click(screen.getByRole('button', { name: 'Cancelar' }));
    fireEvent.keyDown(field(), { key: 'Escape' });
    expect(onCancel).toHaveBeenCalledTimes(2);
    expect(parentKeyDown).not.toHaveBeenCalled();
  });

  it('mostra o erro e o botão ocupado', () => {
    render(<Harness error="O arquivo mudou." loading />);
    expect(screen.getByRole('alert').textContent).toBe('O arquivo mudou.');
    expect(screen.getByRole('button', { name: 'Recusar' }).getAttribute('aria-busy')).toBe('true');
  });

  it('pinta o confirmar no tom de recusa', () => {
    render(<Harness tone="danger" />);
    expect(screen.getByRole('button', { name: 'Recusar' }).classList.contains(styles.danger as string)).toBe(true);
  });

  it('limpa o campo ao abrir de novo', () => {
    const { rerender } = render(<Harness />);
    fireEvent.input(field(), { target: { value: 'algo' } });
    rerender(<Harness open={false} />);
    rerender(<Harness open />);
    expect((field() as HTMLTextAreaElement).value).toBe('');
  });

  it('passa className e atributos para a raiz', () => {
    render(<Harness className="extra" data-testid="caixa" />);
    const root = screen.getByTestId('caixa');
    expect(root.className).toContain('extra');
    expect(root.getAttribute('role')).toBe('dialog');
  });

  it('Ctrl+Enter e ⌘+Enter confirmam com as dicas ligadas e o Enter sozinho não', () => {
    render(<Harness keyHints />);
    fireEvent.input(field(), { target: { value: 'x' } });
    fireEvent.keyDown(field(), { key: 'Enter' });
    expect(onConfirm).not.toHaveBeenCalled();
    fireEvent.keyDown(field(), { key: 'Enter', ctrlKey: true });
    fireEvent.keyDown(field(), { key: 'Enter', metaKey: true });
    expect(onConfirm.mock.calls).toEqual([['x'], ['x']]);
  });

  it('Ctrl+Enter sem o texto obrigatório avisa e não confirma', () => {
    render(<Harness keyHints required />);
    fireEvent.keyDown(field(), { key: 'Enter', ctrlKey: true });
    expect(onConfirm).not.toHaveBeenCalled();
    expect(screen.getByRole('alert').textContent).toBe('Obrigatório');
  });

  it('as dicas mostram Esc e Ctrl+Enter sem mudar o nome dos botões', () => {
    render(<Harness keyHints />);
    for (const [name, key] of [['Cancelar', 'Esc'], ['Recusar', 'Ctrl+Enter']]) {
      const hint = within(screen.getByRole('button', { name })).getByText(key);
      expect(hint.tagName).toBe('KBD');
      expect(hint.getAttribute('aria-hidden')).toBe('true');
    }
    expect(blockOf(popoverCss, '.actions .key', '(max-width: 760px)').display).toBe('none');
  });

  it('sem keyHints não há dica nem Ctrl+Enter', () => {
    const { container } = render(<Harness />);
    expect(container.querySelector('kbd')).toBeNull();
    fireEvent.keyDown(field(), { key: 'Enter', ctrlKey: true });
    expect(onConfirm).not.toHaveBeenCalled();
  });

  it('abre com o texto inicial', () => {
    render(<Harness required initialText="sem o aparelho" />);
    expect((field() as HTMLTextAreaElement).value).toBe('sem o aparelho');
    fireEvent.keyDown(field(), { key: 'Enter' });
    fireEvent.click(screen.getByRole('button', { name: 'Recusar' }));
    expect(onConfirm).toHaveBeenCalledWith('sem o aparelho');
  });
});
