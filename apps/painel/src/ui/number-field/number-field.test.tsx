import { useState } from 'react';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { NumberField } from './number-field';
import axe from 'axe-core';
import css from './number-field.module.css?raw';

afterEach(cleanup);

const LABEL = 'Tempo-limite no baseline';

describe('NumberField', () => {
  it('liga o rótulo ao campo numérico', () => {
    render(<NumberField label={LABEL} value={1} min={0} max={3600} onChange={() => undefined} />);
    const field = screen.getByRole('spinbutton', { name: LABEL });
    expect(field.getAttribute('min')).toBe('0');
    expect(field.getAttribute('max')).toBe('3600');
  });

  it('mostra o valor e o vazio com null', () => {
    const { unmount } = render(<NumberField label={LABEL} value={120} onChange={() => undefined} />);
    expect((screen.getByRole('spinbutton') as HTMLInputElement).value).toBe('120');
    unmount();
    render(<NumberField label={LABEL} value={null} onChange={() => undefined} />);
    expect((screen.getByRole('spinbutton') as HTMLInputElement).value).toBe('');
  });

  it('mostra a unidade e a liga ao campo', () => {
    render(<NumberField label={LABEL} value={1} unit="s" onChange={() => undefined} />);
    const unit = screen.getByText('s');
    const describedBy = screen.getByRole('spinbutton').getAttribute('aria-describedby') ?? '';
    expect(describedBy.split(' ')).toContain(unit.id);
  });

  it('chama onChange com o número digitado', () => {
    const onChange = vi.fn();
    render(<NumberField label={LABEL} value={1} onChange={onChange} />);
    fireEvent.input(screen.getByRole('spinbutton'), { target: { value: '300' } });
    expect(onChange).toHaveBeenCalledWith(300);
  });

  it('aceita número fora da faixa para o erro aparecer', () => {
    const onChange = vi.fn();
    render(<NumberField label={LABEL} value={1} min={0} max={3600} onChange={onChange} />);
    fireEvent.input(screen.getByRole('spinbutton'), { target: { value: '-1' } });
    expect(onChange).toHaveBeenCalledWith(-1);
  });

  it('chama onChange com null no campo vazio', () => {
    const onChange = vi.fn();
    render(<NumberField label={LABEL} value={1} onChange={onChange} />);
    fireEvent.input(screen.getByRole('spinbutton'), { target: { value: '' } });
    expect(onChange).toHaveBeenCalledWith(null);
  });

  it('chama onChange com null em texto que não é número', () => {
    const onChange = vi.fn();
    render(<NumberField label={LABEL} value={1} onChange={onChange} />);
    fireEvent.input(screen.getByRole('spinbutton'), { target: { value: 'abc' } });
    expect(onChange).toHaveBeenCalledWith(null);
  });

  it('liga a ajuda por aria-describedby', () => {
    render(<NumberField label={LABEL} value={1} help="0 sem limite." onChange={() => undefined} />);
    const id = screen.getByRole('spinbutton').getAttribute('aria-describedby') ?? '';
    expect(document.getElementById(id)?.textContent).toBe('0 sem limite.');
  });

  it('mostra o erro com role alert e marca o campo inválido', () => {
    const error = 'Use um valor de 0 a 3600 segundos.';
    const { unmount } = render(
      <NumberField label={LABEL} value={-1} error={error} onChange={() => undefined} />,
    );
    const alert = screen.getByRole('alert');
    expect(alert.textContent).toBe(error);
    const field = screen.getByRole('spinbutton');
    expect(field.getAttribute('aria-invalid')).toBe('true');
    expect((field.getAttribute('aria-describedby') ?? '').split(' ')).toContain(alert.id);
    unmount();
    render(<NumberField label={LABEL} value={1} onChange={() => undefined} />);
    expect(screen.getByRole('spinbutton').hasAttribute('aria-invalid')).toBe(false);
  });

  it('passa className e atributos para a raiz', () => {
    render(
      <NumberField
        label={LABEL}
        value={1}
        onChange={() => undefined}
        className="extra"
        data-testid="campo"
      />,
    );
    const root = screen.getByTestId('campo');
    expect(root.classList.contains('extra')).toBe(true);
    expect(root.contains(screen.getByRole('spinbutton'))).toBe(true);
  });

  describe('passos', () => {
    function Stateful(props: { start: number | null; min?: number; max?: number; step?: number }) {
      const [value, setValue] = useState<number | null>(props.start);
      return <NumberField label="Limite" value={value} min={props.min} max={props.max} step={props.step} onChange={setValue} />;
    }
    const field = () => screen.getByRole('spinbutton') as HTMLInputElement;

    it('não mostra os botões de passo sem step', () => {
      render(<Stateful start={1} />);
      expect(screen.queryByRole('button', { name: 'Aumentar Limite' })).toBeNull();
      expect(screen.queryByRole('button', { name: 'Diminuir Limite' })).toBeNull();
    });

    it('o passo aumenta e diminui a partir do valor digitado', () => {
      render(<Stateful start={1} step={1} />);
      fireEvent.input(field(), { target: { value: '7' } });
      fireEvent.click(screen.getByRole('button', { name: 'Aumentar Limite' }));
      expect(field().value).toBe('8');
      fireEvent.click(screen.getByRole('button', { name: 'Diminuir Limite' }));
      expect(field().value).toBe('7');
    });

    it('o passo respeita min e max', () => {
      const { unmount } = render(<Stateful start={0} min={0} step={1} />);
      expect((screen.getByRole('button', { name: 'Diminuir Limite' }) as HTMLButtonElement).disabled).toBe(true);
      unmount();
      render(<Stateful start={3} max={3} step={1} />);
      expect((screen.getByRole('button', { name: 'Aumentar Limite' }) as HTMLButtonElement).disabled).toBe(true);
    });

    it('o passo a partir do campo vazio começa em min ou em 0', () => {
      const { unmount } = render(<Stateful start={null} min={5} step={1} />);
      fireEvent.click(screen.getByRole('button', { name: 'Aumentar Limite' }));
      expect(field().value).toBe('6');
      unmount();
      render(<Stateful start={null} step={2} />);
      fireEvent.click(screen.getByRole('button', { name: 'Aumentar Limite' }));
      expect(field().value).toBe('2');
    });
  });

  it('o peso da fonte vem do token', () => {
    expect(css).toContain('font-weight: var(--font-weight-semibold, 600)');
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <NumberField label={LABEL} value={1} min={0} max={3600} unit="s" step={1} onChange={() => undefined} />
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });

  it('esconde o rótulo na tela e mantém o nome acessível com hideLabel', () => {
    const { container, unmount } = render(<NumberField label="Porta" hideLabel value={null} onChange={() => {}} />);
    expect(container.querySelector('label')?.className).toContain('labelHidden');
    expect(screen.getByLabelText('Porta')).toBeTruthy();
    unmount();
    const plain = render(<NumberField label="Porta" value={null} onChange={() => {}} />);
    expect(plain.container.querySelector('label')?.className ?? '').not.toContain('labelHidden');
  });
});
