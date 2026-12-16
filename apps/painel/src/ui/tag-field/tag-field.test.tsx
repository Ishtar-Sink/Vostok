import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { createRef } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { TagField, type TagFieldProps } from './tag-field';

afterEach(cleanup);

function setup(props: Partial<TagFieldProps> = {}) {
  const onChange = vi.fn();
  render(<TagField label="Extensões" value={['txt']} onChange={onChange} {...props} />);
  return { onChange, input: screen.getByRole('textbox', { name: 'Extensões' }) as HTMLInputElement };
}

describe('TagField', () => {
  it('lista as etiquetas com o botão Remover', () => {
    setup();
    expect(screen.getByRole('list', { name: 'Extensões adicionadas' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Remover txt' })).toBeTruthy();
  });

  it('Enter acrescenta a etiqueta sem # e sem espaços', async () => {
    const user = userEvent.setup();
    const { onChange, input } = setup();
    await user.type(input, '#json{Enter}');
    expect(onChange).toHaveBeenCalledWith(['txt', 'json']);
  });

  it('a vírgula acrescenta', async () => {
    const user = userEvent.setup();
    const { onChange, input } = setup();
    await user.type(input, 'log,');
    expect(onChange).toHaveBeenCalledWith(['txt', 'log']);
  });

  it('repetida ignora sem diferenciar maiúsculas', async () => {
    const user = userEvent.setup();
    const { onChange, input } = setup();
    await user.type(input, 'TXT{Enter}');
    expect(onChange).not.toHaveBeenCalled();
  });

  it('Backspace no campo vazio remove a última', async () => {
    const user = userEvent.setup();
    const { onChange, input } = setup();
    await user.click(input);
    await user.keyboard('{Backspace}');
    expect(onChange).toHaveBeenCalledWith([]);
  });

  it('listLabel e removeLabel mudam os nomes', () => {
    setup({ listLabel: 'Tipos', removeLabel: (tag) => 'Tirar ' + tag });
    expect(screen.getByRole('list', { name: 'Tipos' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Tirar txt' })).toBeTruthy();
  });

  it('perder o foco confirma o texto e chama onBlur', async () => {
    const user = userEvent.setup();
    const onBlur = vi.fn();
    const { onChange, input } = setup({ onBlur });
    await user.type(input, 'md');
    await user.tab();
    expect(onChange).toHaveBeenCalledWith(['txt', 'md']);
    expect(onBlur).toHaveBeenCalledTimes(1);
  });

  it('erro aparece como alerta e marca o campo inválido', () => {
    const { input } = setup({ error: 'Inválido' });
    expect(screen.getByRole('alert').textContent).toBe('Inválido');
    expect(input.getAttribute('aria-invalid')).toBe('true');
  });

  it('help liga por aria-describedby', () => {
    const { input } = setup({ help: 'Sem ponto' });
    const id = input.getAttribute('aria-describedby');
    expect(id).toBeTruthy();
    expect(document.getElementById((id as string).split(' ').pop() as string)?.textContent).toBe('Sem ponto');
  });

  it('ref chega ao input', () => {
    const ref = createRef<HTMLInputElement>();
    const { input } = setup({ ref });
    expect(ref.current).toBe(input);
  });

  it('não tem violação de acessibilidade', async () => {
    const onChange = vi.fn();
    const { container } = render(
      <main>
        <TagField label="Extensões" value={['txt']} onChange={onChange} help="Sem ponto" />
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });

  it('esconde o rótulo na tela e mantém o nome acessível com hideLabel', () => {
    const { container, unmount } = render(<TagField label="Porta" hideLabel value={[]} onChange={() => {}} />);
    expect(container.querySelector('label')?.className).toContain('labelHidden');
    expect(screen.getByLabelText('Porta')).toBeTruthy();
    unmount();
    const plain = render(<TagField label="Porta" value={[]} onChange={() => {}} />);
    expect(plain.container.querySelector('label')?.className ?? '').not.toContain('labelHidden');
  });
});
