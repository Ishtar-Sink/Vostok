import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import axe from 'axe-core';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createRef, useState } from 'react';
import { Autocomplete } from './autocomplete';

const OPTIONS = [
  { value: '', label: 'Todas as categorias' },
  { value: 'moradia', label: 'Moradia' },
  { value: 'mercado', label: 'Mercado' },
  { value: 'transporte', label: 'Transporte' },
  { value: 'lazer', label: 'Lazer' },
  { value: 'saude', label: 'Saúde' },
] as const;

function Single({
  initial = '',
  onChange,
  error,
  disabled,
  name,
}: {
  initial?: string | null;
  onChange?: (value: string | null) => void;
  error?: string;
  disabled?: boolean;
  name?: string;
}) {
  const [value, setValue] = useState<string | null>(initial);
  return (
    <Autocomplete
      label="Categoria"
      options={OPTIONS}
      emptyText="Nenhuma categoria encontrada"
      value={value}
      onChange={(next) => {
        setValue(next);
        onChange?.(next);
      }}
      {...(error ? { error } : {})}
      {...(disabled ? { disabled } : {})}
      {...(name ? { name } : {})}
    />
  );
}

function Multiple({ initial = [], name }: { initial?: string[]; name?: string }) {
  const [value, setValue] = useState<string[]>(initial);
  return (
    <Autocomplete
      multiple
      label="Categoria"
      options={OPTIONS}
      emptyText="Nenhuma categoria encontrada"
      value={value}
      onChange={(next) => {
        setValue(next);
      }}
      listLabel="Categorias escolhidas"
      removeLabel={(label) => `Remover ${label}`}
      {...(name ? { name } : {})}
    />
  );
}

const combobox = () => screen.getByRole('combobox', { name: 'Categoria' });

beforeAll(() => {
  Element.prototype.scrollIntoView = vi.fn();
});

async function violacoes(container: HTMLElement) {
  const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
  return resultado.violations.map((violacao) => violacao.id);
}

afterEach(cleanup);

describe('Autocomplete', () => {
  it('não tem violações do axe', async () => {
    const { container } = render(<Single />);
    expect(await violacoes(container)).toEqual([]);
    await userEvent.click(combobox());
    expect(screen.getByRole('listbox')).not.toBeNull();
    expect(await violacoes(container)).toEqual([]);
  });

  it('expõe um combobox editável nomeado pelo campo', () => {
    const { container } = render(<Single />);
    const input = combobox();
    expect(input.tagName).toBe('INPUT');
    expect(input.getAttribute('aria-autocomplete')).toBe('list');
    expect(input.getAttribute('aria-expanded')).toBe('false');
    expect((input as HTMLInputElement).value).toBe('Todas as categorias');
    expect(container.querySelector('select')).toBeNull();
  });

  it('filtra as opções ao digitar, ignorando caixa e acentos', async () => {
    render(<Single />);
    const input = combobox();
    await userEvent.click(input);
    await userEvent.keyboard('sau');
    expect(screen.getAllByRole('option').map((o) => o.textContent)).toEqual(['Saúde']);
    await userEvent.clear(input);
    await userEvent.keyboard('MER');
    expect(screen.getAllByRole('option').map((o) => o.textContent)).toEqual(['Mercado']);
    expect(input.getAttribute('aria-expanded')).toBe('true');
    expect(input.getAttribute('aria-controls')).toBe(screen.getByRole('listbox').id);
  });

  it('escolhe a opção ativa com as setas e Enter', async () => {
    const onChange = vi.fn();
    render(<Single initial={null} onChange={onChange} />);
    const input = combobox();
    await userEvent.tab();
    expect(document.activeElement).toBe(input);
    await userEvent.keyboard('{ArrowDown}');
    const options = screen.getAllByRole('option');
    expect(options).toHaveLength(6);
    expect(input.getAttribute('aria-activedescendant')).toBe(options[0]?.id);
    await userEvent.keyboard('{ArrowDown}{ArrowDown}{ArrowUp}');
    const active = screen.getByRole('option', { name: 'Moradia' });
    expect(input.getAttribute('aria-activedescendant')).toBe(active.id);
    await userEvent.keyboard('{Enter}');
    expect(onChange).toHaveBeenCalledTimes(1);
    expect(onChange).toHaveBeenCalledWith('moradia');
    expect(screen.queryByRole('listbox')).toBeNull();
    expect((input as HTMLInputElement).value).toBe('Moradia');
  });

  it('fecha com Escape e mantém o valor anterior', async () => {
    const onChange = vi.fn();
    const onParentKeyDown = vi.fn();
    render(
      // eslint-disable-next-line jsx-a11y/no-static-element-interactions
      <div onKeyDown={onParentKeyDown}>
        <Single initial="mercado" onChange={onChange} />
      </div>,
    );
    const input = combobox();
    await userEvent.click(input);
    await userEvent.keyboard('tra');
    expect(screen.getByRole('listbox')).not.toBeNull();
    onParentKeyDown.mockClear();
    const notCancelled = fireEvent.keyDown(input, { key: 'Escape' });
    expect(notCancelled).toBe(false);
    expect(onParentKeyDown).not.toHaveBeenCalled();
    expect(screen.queryByRole('listbox')).toBeNull();
    expect((input as HTMLInputElement).value).toBe('Mercado');
    expect(onChange).not.toHaveBeenCalled();
  });

  it('mostra o texto de vazio e mantém o valor anterior', async () => {
    const onChange = vi.fn();
    render(<Single initial="mercado" onChange={onChange} />);
    const input = combobox();
    await userEvent.click(input);
    await userEvent.keyboard('xyz');
    expect(screen.getByRole('status').textContent).toContain('Nenhuma categoria encontrada');
    expect(screen.queryAllByRole('option')).toHaveLength(0);
    expect(input.getAttribute('aria-expanded')).toBe('false');
    await userEvent.keyboard('{Enter}');
    expect(onChange).not.toHaveBeenCalled();
    await userEvent.tab();
    expect((input as HTMLInputElement).value).toBe('Mercado');
  });

  it('escolhe uma opção com o mouse', async () => {
    const onChange = vi.fn();
    render(<Single onChange={onChange} />);
    await userEvent.click(combobox());
    expect(screen.getAllByRole('option')).toHaveLength(6);
    await userEvent.click(screen.getByRole('option', { name: 'Lazer' }));
    expect(onChange).toHaveBeenCalledWith('lazer');
    expect(screen.queryByRole('listbox')).toBeNull();
  });

  it('fecha com clique fora e restaura o texto', async () => {
    const onChange = vi.fn();
    render(
      <>
        <Single initial="mercado" onChange={onChange} />
        <button type="button">Fora</button>
      </>,
    );
    const input = combobox();
    await userEvent.click(input);
    await userEvent.keyboard('mo');
    expect(screen.getByRole('listbox')).not.toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Fora' }));
    expect(screen.queryByRole('listbox')).toBeNull();
    expect((input as HTMLInputElement).value).toBe('Mercado');
    expect(onChange).not.toHaveBeenCalled();
  });

  it('escolhe várias opções e mantém a lista aberta', async () => {
    render(<Multiple />);
    const input = combobox();
    await userEvent.click(input);
    await userEvent.keyboard('la{Enter}');
    await userEvent.keyboard('tra{Enter}');
    expect(screen.getByRole('listbox')).not.toBeNull();
    expect((input as HTMLInputElement).value).toBe('');
    const pills = screen.getByRole('list', { name: 'Categorias escolhidas' });
    expect(pills.textContent).toContain('Lazer');
    expect(pills.textContent).toContain('Transporte');
    const listbox = screen.getByRole('listbox');
    expect(listbox.getAttribute('aria-multiselectable')).toBe('true');
    const selected = screen
      .getAllByRole('option')
      .filter((option) => option.getAttribute('aria-selected') === 'true');
    expect(selected.map((o) => o.textContent)).toEqual(['Transporte', 'Lazer']);
  });

  it('remove cada opção escolhida', async () => {
    render(<Multiple initial={['lazer', 'transporte']} />);
    const input = combobox();
    await userEvent.click(screen.getByRole('button', { name: 'Remover Lazer' }));
    const pills = screen.getByRole('list', { name: 'Categorias escolhidas' });
    expect(pills.textContent).not.toContain('Lazer');
    expect(pills.textContent).toContain('Transporte');
    expect(document.activeElement).toBe(input);
    await userEvent.keyboard('{Backspace}');
    expect(screen.queryByRole('list', { name: 'Categorias escolhidas' })).toBeNull();
    // Escolhe de novo e desmarca com Enter sobre a opção já escolhida.
    await userEvent.keyboard('la{Enter}');
    expect(screen.getByRole('list', { name: 'Categorias escolhidas' }).textContent).toContain('Lazer');
    await userEvent.keyboard('{Enter}');
    expect(screen.queryByRole('list', { name: 'Categorias escolhidas' })).toBeNull();
  });

  it('mostra o erro com role alert e aria-invalid', () => {
    render(<Single error="Escolha uma categoria." />);
    const alert = screen.getByRole('alert');
    expect(alert.textContent).toContain('Escolha uma categoria.');
    expect(combobox().getAttribute('aria-invalid')).toBe('true');
    expect(combobox().getAttribute('aria-describedby')).toContain(alert.id);
  });

  it('não abre quando desabilitado', async () => {
    render(<Single disabled />);
    await userEvent.click(combobox());
    fireEvent.keyDown(combobox(), { key: 'ArrowDown' });
    expect(screen.queryByRole('listbox')).toBeNull();
  });

  it('envia o valor por campos ocultos', () => {
    const { container, unmount } = render(<Single initial="mercado" name="categoria" />);
    const hidden = container.querySelectorAll('input[type=hidden][name=categoria]');
    expect(hidden).toHaveLength(1);
    expect(hidden[0].getAttribute('value')).toBe('mercado');
    unmount();
    const multi = render(<Multiple initial={['lazer', 'saude']} name="categoria" />);
    expect(multi.container.querySelectorAll('input[type=hidden][name=categoria]')).toHaveLength(2);
  });

  it('usa os textos padrão em pt-br', async () => {
    function SingleDefaults() {
      const [value, setValue] = useState<string | null>('');
      return <Autocomplete label="Categoria" options={OPTIONS} value={value} onChange={setValue} />;
    }
    function MultipleDefaults() {
      const [value, setValue] = useState<string[]>(['moradia']);
      return (
        <Autocomplete
          multiple
          label="Categoria"
          options={OPTIONS}
          value={value}
          onChange={setValue}
        />
      );
    }
    const single = render(<SingleDefaults />);
    await userEvent.click(combobox());
    await userEvent.keyboard('zzz');
    expect(screen.getByRole('status').textContent).toContain('Nenhuma opção encontrada');
    single.unmount();
    render(<MultipleDefaults />);
    expect(screen.getByRole('list', { name: 'Categoria escolhidas' })).not.toBeNull();
    expect(screen.getByRole('button', { name: 'Remover Moradia' })).not.toBeNull();
  });

  it('ct12 mostra os textos substituídos', async () => {
    render(
      <Autocomplete
        multiple
        label="Categoria"
        options={OPTIONS}
        value={['moradia']}
        onChange={() => undefined}
        emptyText="No option found"
        listLabel="Chosen categories"
        removeLabel={(label) => `Remove ${label}`}
      />,
    );
    await userEvent.click(combobox());
    await userEvent.keyboard('zzz');
    expect(screen.getByRole('status').textContent).toContain('No option found');
    expect(screen.getByRole('list', { name: 'Chosen categories' })).not.toBeNull();
    expect(screen.getByRole('button', { name: 'Remove Moradia' })).not.toBeNull();
  });

  it('ct13 repassa className, style, atributos data e ref ao campo', () => {
    const ref = createRef<HTMLInputElement>();
    render(
      <Autocomplete
        label="Categoria"
        options={OPTIONS}
        value=""
        onChange={() => undefined}
        ref={ref}
        className="extra"
        style={{ marginTop: 'var(--s2)' }}
        data-kind="categoria"
      />,
    );
    const input = combobox();
    expect(input.classList.contains('extra')).toBe(true);
    expect(input.className).toMatch(/control/);
    expect(input.style.marginTop).toBe('var(--s2)');
    expect(input.getAttribute('data-kind')).toBe('categoria');
    expect(ref.current).toBe(input);
  });
});
