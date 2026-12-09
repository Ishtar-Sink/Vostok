import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { FileDrop } from './file-drop';

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const LABEL = 'Arraste arquivos aqui ou clique para escolher';

function makeFile(name: string, size = 10, type = 'image/png') {
  return new File([new Uint8Array(size)], name, { type });
}

describe('FileDrop', () => {
  it('é um botão nomeado pelo rótulo e ligado à ajuda', () => {
    render(<FileDrop label={LABEL} onFiles={() => undefined} help="Até 1 MB" />);
    const button = screen.getByRole('button', { name: LABEL });
    const help = screen.getByText('Até 1 MB');
    expect(button.getAttribute('aria-describedby')).toBe(help.id);
  });

  it('abre a escolha do arquivo no clique e no Enter', async () => {
    const user = userEvent.setup();
    const spy = vi.spyOn(HTMLInputElement.prototype, 'click');
    render(<FileDrop label={LABEL} onFiles={() => undefined} />);
    const button = screen.getByRole('button', { name: LABEL });
    await user.click(button);
    expect(spy).toHaveBeenCalledTimes(1);
    button.blur();
    await user.tab();
    expect(document.activeElement).toBe(button);
    await user.keyboard('{Enter}');
    expect(spy).toHaveBeenCalledTimes(2);
  });

  it('entrega o arquivo escolhido em onFiles', async () => {
    const user = userEvent.setup();
    const onFiles = vi.fn();
    const { container } = render(<FileDrop label={LABEL} onFiles={onFiles} />);
    const file = makeFile('ata.png');
    await user.upload(container.querySelector('input[type="file"]') as HTMLInputElement, file);
    expect(onFiles).toHaveBeenCalledWith([file]);
  });

  it('sem multiple entrega só o primeiro arquivo', () => {
    const onFiles = vi.fn();
    const { rerender } = render(<FileDrop label={LABEL} onFiles={onFiles} data-testid="drop" />);
    const first = makeFile('a.png');
    const second = makeFile('b.png');
    fireEvent.drop(screen.getByTestId('drop'), { dataTransfer: { files: [first, second] } });
    expect(onFiles).toHaveBeenLastCalledWith([first]);
    rerender(<FileDrop label={LABEL} onFiles={onFiles} data-testid="drop" multiple />);
    fireEvent.drop(screen.getByTestId('drop'), { dataTransfer: { files: [first, second] } });
    expect(onFiles).toHaveBeenLastCalledWith([first, second]);
  });

  it('entrega o arquivo solto e marca a área enquanto arrasta', () => {
    const onFiles = vi.fn();
    render(<FileDrop label={LABEL} onFiles={onFiles} data-testid="drop" />);
    const root = screen.getByTestId('drop');
    const button = screen.getByRole('button', { name: LABEL });
    fireEvent.dragEnter(root);
    expect(button.className).toMatch(/over/);
    const file = makeFile('ata.png');
    fireEvent.drop(root, { dataTransfer: { files: [file] } });
    expect(onFiles).toHaveBeenCalledWith([file]);
    expect(button.className).not.toMatch(/over/);
  });

  it('cola o arquivo só quando paste está ligado', () => {
    const onFiles = vi.fn();
    const file = makeFile('ata.png');
    const { rerender } = render(<FileDrop label={LABEL} onFiles={onFiles} paste />);
    fireEvent.paste(document.body, { clipboardData: { files: [file] } });
    expect(onFiles).toHaveBeenCalledTimes(1);
    expect(onFiles).toHaveBeenCalledWith([file]);
    rerender(<FileDrop label={LABEL} onFiles={onFiles} />);
    fireEvent.paste(document.body, { clipboardData: { files: [file] } });
    expect(onFiles).toHaveBeenCalledTimes(1);
  });

  it('descarta o arquivo acima de maxSize e avisa', () => {
    const onFiles = vi.fn();
    render(<FileDrop label={LABEL} onFiles={onFiles} maxSize={1048576} multiple data-testid="drop" />);
    const big = makeFile('grande.png', 2097152);
    const small = makeFile('pequeno.png');
    fireEvent.drop(screen.getByTestId('drop'), { dataTransfer: { files: [big, small] } });
    expect(onFiles).toHaveBeenCalledWith([small]);
    expect(screen.getByRole('alert').textContent).toBe('grande.png passa do limite de 1 MB');
    onFiles.mockClear();
    fireEvent.drop(screen.getByTestId('drop'), { dataTransfer: { files: [big] } });
    expect(onFiles).not.toHaveBeenCalled();
  });

  it('descarta o arquivo fora de accept e avisa', () => {
    const onFiles = vi.fn();
    render(<FileDrop label={LABEL} onFiles={onFiles} accept="image/*,.txt" multiple data-testid="drop" />);
    const png = makeFile('ata.png');
    const txt = makeFile('log.txt', 10, 'text/plain');
    const exe = makeFile('script.exe', 10, 'application/octet-stream');
    fireEvent.drop(screen.getByTestId('drop'), { dataTransfer: { files: [png, txt, exe] } });
    expect(onFiles).toHaveBeenCalledWith([png, txt]);
    expect(screen.getByRole('alert').textContent).toBe('script.exe não é um tipo aceito');
  });

  it('mostra error com role alert ligado ao botão', () => {
    render(
      <FileDrop label={LABEL} onFiles={() => undefined} error="Anexo obrigatório" accept=".txt" data-testid="drop" />,
    );
    fireEvent.drop(screen.getByTestId('drop'), { dataTransfer: { files: [makeFile('x.png')] } });
    const alert = screen.getByRole('alert');
    expect(alert.textContent).toBe('Anexo obrigatório');
    expect(screen.getByRole('button', { name: LABEL }).getAttribute('aria-describedby')).toBe(alert.id);
  });

  it('não tem violações de axe com ajuda e erro', async () => {
    const { container } = render(
      <FileDrop label={LABEL} onFiles={() => undefined} help="Até 1 MB" error="Anexo obrigatório" />,
    );
    const results = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations).toEqual([]);
  });
});
