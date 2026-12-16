import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import axe from 'axe-core';
import css from './select-field.module.css?raw';
import { createRef, useState } from 'react';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { SelectField } from './select-field';

const options = [
  { value: 'a', label: 'Alfa' },
  { value: 'b', label: 'Beta' },
  { value: 'c', label: 'Gama' },
  { value: 'd', label: 'Delta' },
];

function Controlled({ error }: { error?: string }) {
  const [value, setValue] = useState('a');
  return (
    <SelectField
      label="Tipo"
      options={options}
      value={value}
      onChange={setValue}
      {...(error ? { error } : {})}
    />
  );
}

beforeAll(() => {
  Element.prototype.scrollIntoView = vi.fn();
});

async function violacoes(container: HTMLElement) {
  const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
  return resultado.violations.map((violacao) => violacao.id);
}

afterEach(cleanup);

describe('SelectField', () => {
  it('não tem violações do axe', async () => {
    const { container } = render(<Controlled />);
    expect(await violacoes(container)).toEqual([]);
  });

  it('mantém a lista rolável alcançável pelo teclado (tabindex 0) sem violações do axe', async () => {
    const { container } = render(<Controlled />);
    await userEvent.click(screen.getByLabelText('Tipo'));
    const list = screen.getByRole('listbox');
    expect(list.getAttribute('tabindex')).toBe('0');
    expect(document.activeElement).toBe(list);
    expect(await violacoes(container)).toEqual([]);
  });

  it('ignora a rolagem causada pela abertura, mas fecha numa rolagem posterior da página', async () => {
    let now = 1000;
    const clock = vi.spyOn(performance, 'now').mockImplementation(() => now);
    try {
      render(<Controlled />);
      await userEvent.click(screen.getByLabelText('Tipo'));
      fireEvent.scroll(document);
      expect(screen.getByRole('listbox')).not.toBeNull();
      now += 1000;
      fireEvent.scroll(document);
      expect(screen.queryByRole('listbox')).toBeNull();
    } finally {
      clock.mockRestore();
    }
  });

  it('não fecha na rolagem causada por mover a opção ativa', async () => {
    let now = 1000;
    const clock = vi.spyOn(performance, 'now').mockImplementation(() => now);
    try {
      render(<Controlled />);
      await userEvent.click(screen.getByLabelText('Tipo'));
      now += 1000;
      await userEvent.keyboard('{ArrowDown}');
      fireEvent.scroll(document);
      expect(screen.getByRole('listbox')).not.toBeNull();
    } finally {
      clock.mockRestore();
    }
  });

  it('liga o rótulo ao controle', () => {
    render(<Controlled />);
    const control = screen.getByLabelText('Tipo');
    expect(control.tagName).toBe('BUTTON');
    expect(control.getAttribute('aria-haspopup')).toBe('listbox');
  });

  it('mostra o erro com role alert e aria-invalid', () => {
    render(<Controlled error="Escolha um tipo" />);
    expect(screen.getByRole('alert').textContent).toContain('Escolha um tipo');
    expect(screen.getByLabelText('Tipo').getAttribute('aria-invalid')).toBe('true');
  });

  it('não renderiza select nativo', () => {
    const { container } = render(<Controlled />);
    expect(container.querySelector('select')).toBeNull();
  });

  it('abre a lista com ArrowDown e escolhe com Enter', async () => {
    render(<Controlled />);
    const trigger = screen.getByLabelText('Tipo');
    trigger.focus();
    await userEvent.keyboard('{ArrowDown}');
    expect(trigger.getAttribute('aria-expanded')).toBe('true');
    expect(screen.getByRole('listbox')).not.toBeNull();
    await userEvent.keyboard('{ArrowDown}{Enter}');
    expect(screen.queryByRole('listbox')).toBeNull();
    expect(trigger.textContent).toContain('Beta');
  });

  it('move com Home e End e salta pelas letras digitadas', async () => {
    render(<Controlled />);
    const trigger = screen.getByLabelText('Tipo');
    trigger.focus();
    await userEvent.keyboard('{ArrowDown}{End}');
    expect(screen.getByRole('option', { name: 'Delta' }).getAttribute('id')).toBeTruthy();
    expect(screen.getByRole('listbox').getAttribute('aria-activedescendant')).toBe(
      screen.getByRole('option', { name: 'Delta' }).id,
    );
    await userEvent.keyboard('{Home}');
    expect(screen.getByRole('listbox').getAttribute('aria-activedescendant')).toBe(
      screen.getByRole('option', { name: 'Alfa' }).id,
    );
    await userEvent.keyboard('g');
    expect(screen.getByRole('listbox').getAttribute('aria-activedescendant')).toBe(
      screen.getByRole('option', { name: 'Gama' }).id,
    );
  });

  it('fecha com Escape e devolve o foco ao gatilho', async () => {
    render(<Controlled />);
    const trigger = screen.getByLabelText('Tipo');
    trigger.focus();
    await userEvent.keyboard('{Enter}');
    expect(screen.getByRole('listbox')).not.toBeNull();
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('listbox')).toBeNull();
    expect(document.activeElement).toBe(trigger);
  });

  it('ct13 repassa className, style, atributos data e ref ao gatilho', () => {
    const ref = createRef<HTMLButtonElement>();
    render(
      <SelectField
        label="Tipo"
        options={options}
        value="a"
        onChange={() => undefined}
        ref={ref}
        className="extra"
        style={{ marginTop: 'var(--s2)' }}
        data-kind="tipo"
      />,
    );
    const trigger = screen.getByRole('button', { name: /Tipo/ });
    expect(trigger.classList.contains('extra')).toBe(true);
    expect(trigger.className).toMatch(/control/);
    expect(trigger.style.marginTop).toBe('var(--s2)');
    expect(trigger.getAttribute('data-kind')).toBe('tipo');
    expect(ref.current).toBe(trigger);
  });

  it('mostra o placeholder quando nenhuma opção casa com o valor', () => {
    render(
      <SelectField
        label="Tipo"
        options={options}
        value=""
        onChange={() => undefined}
        placeholder="Selecione"
      />,
    );
    expect(screen.getByRole('button', { name: 'Tipo Selecione' })).not.toBeNull();
  });

  // Regressão: sem reset global no app, o controle de largura total com padding passava da borda.
  it('mantém o controle de largura total dentro do contêiner com box-sizing border-box', () => {
    const block = /\.control\s*\{([^}]*)\}/.exec(css)?.[1] ?? '';
    expect(block).toMatch(/box-sizing:\s*border-box/);
  });

  it('esconde o rótulo na tela e mantém o nome acessível com hideLabel', () => {
    const { container, unmount } = render(<SelectField label="Porta" hideLabel options={[{ value: 'a', label: 'A' }]} value="a" onChange={() => {}} />);
    expect(container.querySelector('label')?.className).toContain('labelHidden');
    expect(screen.getByLabelText('Porta')).toBeTruthy();
    unmount();
    const plain = render(<SelectField label="Porta" options={[{ value: 'a', label: 'A' }]} value="a" onChange={() => {}} />);
    expect(plain.container.querySelector('label')?.className ?? '').not.toContain('labelHidden');
  });
});
