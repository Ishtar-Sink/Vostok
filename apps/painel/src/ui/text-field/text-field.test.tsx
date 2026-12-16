import { afterEach, describe, expect, it } from 'vitest';
import axe from 'axe-core';
import css from './text-field.module.css?raw';
import { createRef } from 'react';
import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { TextField } from './text-field';

async function violacoes(container: HTMLElement) {
  const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
  return resultado.violations.map((violacao) => violacao.id);
}

afterEach(cleanup);

describe('TextField', () => {
  it('não tem violações do axe', async () => {
    const { container } = render(<TextField label="Nome" help="Como aparece na lista" />);
    expect(await violacoes(container)).toEqual([]);
  });

  it('liga o rótulo ao controle', () => {
    render(<TextField label="Nome" help="Ajuda" />);
    const input = screen.getByLabelText('Nome');
    expect(((input).getAttribute('aria-describedby') ?? '').split(' ').map((id) => document.getElementById(id)?.textContent).join(' ')).toBe('Ajuda');
  });

  it('mostra o erro com role alert e aria-invalid', () => {
    render(<TextField label="Nome" error="Informe o nome" />);
    expect(screen.getByRole('alert').textContent).toContain('Informe o nome');
    expect(screen.getByLabelText('Nome').getAttribute('aria-invalid')).toBe('true');
    expect(((screen.getByLabelText('Nome')).getAttribute('aria-describedby') ?? '').split(' ').map((id) => document.getElementById(id)?.textContent).join(' ')).toBe('Informe o nome');
  });

  it('digita pelo teclado depois de tabular até o campo', async () => {
    const user = userEvent.setup();
    render(<TextField label="Nome" />);
    await user.tab();
    const input = screen.getByLabelText('Nome');
    expect(document.activeElement).toBe(input);
    await user.keyboard('Ana');
    expect((input as HTMLInputElement).value).toBe('Ana');
  });

  it('ct13 repassa className, style, atributos data e ref ao campo', () => {
    const ref = createRef<HTMLInputElement>();
    render(
      <TextField
        label="Nome"
        ref={ref}
        className="extra"
        style={{ marginTop: 'var(--s2)' }}
        data-kind="nome"
      />,
    );
    const input = screen.getByLabelText('Nome');
    expect(input.classList.contains('extra')).toBe(true);
    expect(input.className).toMatch(/control/);
    expect(input.style.marginTop).toBe('var(--s2)');
    expect(input.getAttribute('data-kind')).toBe('nome');
    expect(ref.current).toBe(input);
  });

  it('mantém um aria-describedby externo junto com a ajuda', () => {
    render(
      <>
        <p id="externo">Dica</p>
        <TextField label="Nome" help="Ajuda" aria-describedby="externo" />
      </>,
    );
    expect(((screen.getByLabelText('Nome')).getAttribute('aria-describedby') ?? '').split(' ').map((id) => document.getElementById(id)?.textContent).join(' ')).toBe('Dica Ajuda');
  });

  // Regressão: sem reset global no app, o controle de largura total com padding passava da borda.
  it('mantém o controle de largura total dentro do contêiner com box-sizing border-box', () => {
    const block = /\.control\s*\{([^}]*)\}/.exec(css)?.[1] ?? '';
    expect(block).toMatch(/box-sizing:\s*border-box/);
  });

  it('esconde o rótulo na tela e mantém o nome acessível com hideLabel', () => {
    const { container, unmount } = render(<TextField label="Porta" hideLabel value="" onChange={() => {}} />);
    expect(container.querySelector('label')?.className).toContain('labelHidden');
    expect(screen.getByLabelText('Porta')).toBeTruthy();
    unmount();
    const plain = render(<TextField label="Porta" value="" onChange={() => {}} />);
    expect(plain.container.querySelector('label')?.className ?? '').not.toContain('labelHidden');
  });
});
