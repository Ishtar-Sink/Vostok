import { createRef, useState } from 'react';
import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { SegmentedField } from './segmented-field';

afterEach(cleanup);

// O jsdom não traz CSS.escape, que o user-event usa para andar entre os rádios.
beforeAll(() => {
  globalThis.CSS ??= {} as typeof CSS;
  globalThis.CSS.escape ??= (value: string) => value.replace(/[^a-zA-Z0-9_-]/g, (char) => `\\${char}`);
});

const options = [
  { value: 'out', label: 'Saída' },
  { value: 'in', label: 'Entrada' },
];

function Controlled() {
  const [value, setValue] = useState('out');
  return <SegmentedField label="Tipo" options={options} value={value} onChange={setValue} />;
}

describe('SegmentedField', () => {
  it('expõe um radiogroup nomeado pela legenda', () => {
    render(<Controlled />);
    expect(screen.getByRole('radiogroup', { name: 'Tipo' })).toBeTruthy();
    expect(screen.getAllByRole('radio')).toHaveLength(2);
    expect((screen.getByRole('radio', { name: 'Saída' }) as HTMLInputElement).checked).toBe(true);
  });

  it('move a escolha com as setas pelo teclado', async () => {
    const user = userEvent.setup();
    render(<Controlled />);
    await user.tab();
    expect(document.activeElement).toBe(screen.getByRole('radio', { name: 'Saída' }));
    await user.keyboard('{ArrowRight}');
    expect((screen.getByRole('radio', { name: 'Entrada' }) as HTMLInputElement).checked).toBe(true);
    await user.keyboard('{ArrowLeft}');
    expect((screen.getByRole('radio', { name: 'Saída' }) as HTMLInputElement).checked).toBe(true);
  });

  it('aplica a classe do tom só nas opções que têm tom', () => {
    render(
      <SegmentedField
        label="Tipo"
        options={[
          { value: 'out', label: 'Saída', tone: 'danger' },
          { value: 'in', label: 'Entrada', tone: 'success' },
          { value: 'other', label: 'Outro' },
        ]}
        value="out"
        onChange={() => undefined}
      />,
    );
    expect(screen.getByText('Saída').className).toMatch(/toneDanger/);
    expect(screen.getByText('Entrada').className).toMatch(/toneSuccess/);
    expect(screen.getByText('Outro').className).not.toMatch(/tone/);
  });

  it('liga o erro ao grupo com role alert', () => {
    render(
      <SegmentedField label="Tipo" options={options} value="out" onChange={() => undefined} error="Escolha um tipo" />,
    );
    const alert = screen.getByRole('alert');
    expect(alert.textContent).toBe('Escolha um tipo');
    expect(screen.getByRole('group', { name: 'Tipo' }).getAttribute('aria-describedby')).toBe(alert.id);
  });

  it('liga a ajuda ao grupo por aria-describedby', () => {
    render(<SegmentedField label="Tipo" options={options} value="out" onChange={() => undefined} help="Mudar depois" />);
    const group = screen.getByRole('group', { name: 'Tipo' });
    const help = screen.getByText('Mudar depois');
    expect(group.getAttribute('aria-describedby')).toBe(help.id);
  });

  it('repassa className, style, data e ref ao fieldset', () => {
    const ref = createRef<HTMLFieldSetElement>();
    render(
      <SegmentedField
        label="Tipo"
        options={options}
        value="out"
        onChange={() => undefined}
        ref={ref}
        className="extra"
        style={{ marginTop: 'var(--s2)' }}
        data-kind="tipo"
      />,
    );
    const group = screen.getByRole('group', { name: 'Tipo' });
    expect(group.className).toMatch(/extra/);
    expect(group.className).toMatch(/root/);
    expect(group.style.marginTop).toBe('var(--s2)');
    expect(group.getAttribute('data-kind')).toBe('tipo');
    expect(ref.current).toBe(group);
  });

  it('chama onBlur quando um segmento perde o foco', () => {
    const onBlur = vi.fn();
    render(<SegmentedField label="Tipo" options={options} value="out" onChange={() => undefined} onBlur={onBlur} />);
    const radio = screen.getByRole('radio', { name: 'Saída' });
    radio.focus();
    radio.blur();
    expect(onBlur).toHaveBeenCalledTimes(1);
  });

  it('aceita todas as props da API da Vega', () => {
    render(
      <SegmentedField
        label="Tipo"
        options={options}
        value="out"
        onChange={() => undefined}
        onBlur={() => undefined}
        name="tipo"
        error="Erro aqui"
        help="Ajuda aqui"
      />,
    );
    const radios = screen.getAllByRole('radio') as HTMLInputElement[];
    expect(radios.map((radio) => radio.name)).toEqual(['tipo', 'tipo']);
    expect(screen.getByRole('alert').textContent).toBe('Erro aqui');
    expect(screen.getByText('Ajuda aqui')).toBeTruthy();
  });

  it('não tem violações de axe com tons', async () => {
    const { container } = render(
      <SegmentedField
        label="Tipo"
        options={[
          { value: 'out', label: 'Saída', tone: 'danger' },
          { value: 'in', label: 'Entrada', tone: 'success' },
          { value: 'other', label: 'Outro', tone: 'neutral' },
        ]}
        value="out"
        onChange={() => undefined}
      />,
    );
    const results = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations).toEqual([]);
  });

  it('esconde o rótulo na tela e mantém o nome acessível com hideLabel', () => {
    const { container, unmount } = render(<SegmentedField label="Porta" hideLabel options={[{ value: 'a', label: 'A' }]} value="a" onChange={() => {}} />);
    expect(container.querySelector('legend')?.className).toContain('labelHidden');
    expect(screen.getByRole('group', { name: 'Porta' })).toBeTruthy();
    unmount();
    const plain = render(<SegmentedField label="Porta" options={[{ value: 'a', label: 'A' }]} value="a" onChange={() => {}} />);
    expect(plain.container.querySelector('legend')?.className ?? '').not.toContain('labelHidden');
  });
});
