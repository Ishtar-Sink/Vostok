import { afterEach, describe, expect, it } from 'vitest';
import axe from 'axe-core';
import css from './text-area-field.module.css?raw';
import { createRef } from 'react';
import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { TextAreaField } from './text-area-field';

const lines = (n: number) => Array.from({ length: n }, () => 'a').join('{Enter}');

function controlBlock(): string {
  const match = /\.control\s*\{([^}]*)\}/.exec(css);
  return match?.[1] ?? '';
}

async function violacoes(container: HTMLElement) {
  const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
  return resultado.violations.map((violacao) => violacao.id);
}

afterEach(cleanup);

describe('TextAreaField', () => {
  it('não tem violações do axe', async () => {
    const { container } = render(
      <TextAreaField label="Redação" help="Ajuda" error="Erro" counter="0 de 30" />,
    );
    expect(await violacoes(container)).toEqual([]);
  });

  it('é nomeado pelo rótulo', () => {
    render(<TextAreaField label="Redação" />);
    expect(screen.getByRole('textbox', { name: 'Redação' }).tagName).toBe('TEXTAREA');
  });

  it('marca o erro com role alert e aria-invalid', () => {
    render(<TextAreaField label="Redação" error="Escreva algo" />);
    const field = screen.getByRole('textbox', { name: 'Redação' });
    expect(screen.getByRole('alert').textContent).toContain('Escreva algo');
    expect(field.getAttribute('aria-invalid')).toBe('true');
    expect(field.getAttribute('aria-describedby')).toContain(screen.getByRole('alert').id);
  });

  it('liga ajuda, contador e erro por aria-describedby', () => {
    render(
      <>
        <p id="externo">Dica</p>
        <TextAreaField
          label="Redação"
          help="Ajuda"
          counter="3 de 30"
          error="Erro"
          aria-describedby="externo"
        />
      </>,
    );
    const field = screen.getByRole('textbox', { name: 'Redação' });
    const ids = (field.getAttribute('aria-describedby') ?? '').split(' ');
    const texts = ids.map((id) => document.getElementById(id)?.textContent);
    expect(texts).toEqual(['Dica', 'Ajuda', '3 de 30', 'Erro']);
  });

  it('não anuncia o contador a cada tecla', () => {
    render(<TextAreaField label="Redação" counter="3 de 30" />);
    const counter = screen.getByText('3 de 30');
    expect(counter.hasAttribute('aria-live')).toBe(false);
    expect(counter.hasAttribute('role')).toBe(false);
  });

  it('cresce com o conteúdo até maxRows', async () => {
    const user = userEvent.setup();
    render(<TextAreaField label="Redação" autoResize minRows={2} maxRows={4} />);
    const field = screen.getByRole('textbox', { name: 'Redação' });
    await user.type(field, lines(6));
    expect(field.getAttribute('rows')).toBe('4');
    await user.clear(field);
    await user.type(field, lines(3));
    expect(field.getAttribute('rows')).toBe('3');
  });

  it('mantém minRows quando vazio', () => {
    render(<TextAreaField label="Redação" autoResize minRows={2} />);
    expect(screen.getByRole('textbox', { name: 'Redação' }).getAttribute('rows')).toBe('2');
  });

  it('mantém a prop rows sem autoResize', async () => {
    const user = userEvent.setup();
    render(<TextAreaField label="Redação" rows={5} />);
    const field = screen.getByRole('textbox', { name: 'Redação' });
    await user.type(field, lines(8));
    expect(field.getAttribute('rows')).toBe('5');
  });

  it('passa className, style, atributos data e ref ao textarea', () => {
    const ref = createRef<HTMLTextAreaElement>();
    render(
      <TextAreaField
        label="Redação"
        ref={ref}
        className="extra"
        style={{ marginTop: 'var(--s2)' }}
        data-kind="texto"
      />,
    );
    const field = screen.getByRole('textbox', { name: 'Redação' });
    expect(field.classList.contains('extra')).toBe(true);
    expect(field.className).toMatch(/control/);
    expect(field.style.marginTop).toBe('var(--s2)');
    expect(field.getAttribute('data-kind')).toBe('texto');
    expect(ref.current).toBe(field);
  });

  it('usa a altura de linha folgada', () => {
    expect(controlBlock()).toMatch(/line-height:\s*var\(--line-height-relaxed/);
  });

  it('mantém o controle de largura total dentro do contêiner com box-sizing border-box', () => {
    expect(controlBlock()).toMatch(/width:\s*100%/);
    expect(controlBlock()).toMatch(/box-sizing:\s*border-box/);
  });

  it('esconde o rótulo na tela e mantém o nome acessível com hideLabel', () => {
    const { container, unmount } = render(<TextAreaField label="Porta" hideLabel value="" onChange={() => {}} />);
    expect(container.querySelector('label')?.className).toContain('labelHidden');
    expect(screen.getByLabelText('Porta')).toBeTruthy();
    unmount();
    const plain = render(<TextAreaField label="Porta" value="" onChange={() => {}} />);
    expect(plain.container.querySelector('label')?.className ?? '').not.toContain('labelHidden');
  });
});
