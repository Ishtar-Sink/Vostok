import { cleanup, fireEvent, render, screen } from '@testing-library/preact';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { COLOR_PATTERN, ColorInput } from './color-input';

afterEach(cleanup);

function Harness({ start, allowEmpty, error, onChange }: { start: string; allowEmpty?: boolean; error?: string; onChange?: (valor: string) => void }) {
  const [value, setValue] = useState(start);
  return (
    <ColorInput
      label="Primária"
      value={value}
      allowEmpty={allowEmpty}
      error={error}
      onChange={(next) => {
        onChange?.(next);
        setValue(next);
      }}
    />
  );
}

const text = () => screen.getByRole('textbox', { name: 'Primária' }) as HTMLInputElement;

describe('ColorInput', () => {
  it('escolher no seletor muda o texto e a prévia na hora', () => {
    render(<Harness start="#6d28d9" />);
    fireEvent.input(screen.getByLabelText('Seletor de cor: Primária'), { target: { value: '#ff0000' } });
    expect(text().value).toBe('#ff0000');
    expect(screen.getByRole('img', { name: 'Prévia da cor #ff0000' })).toBeTruthy();
  });

  it('digitar a cor muda a prévia na hora', () => {
    render(<Harness start="" allowEmpty />);
    fireEvent.input(text(), { target: { value: '#0e7490' } });
    expect(screen.getByRole('img', { name: 'Prévia da cor #0e7490' })).toBeTruthy();
    expect((screen.getByLabelText('Seletor de cor: Primária') as HTMLInputElement).value).toBe('#0e7490');
  });

  it('cor fora do formato marca o campo sem prévia', () => {
    const onChange = vi.fn();
    render(<Harness start="#6d28d9" onChange={onChange} />);
    fireEvent.input(text(), { target: { value: '#12' } });
    expect(text().getAttribute('aria-invalid')).toBe('true');
    expect(screen.getByRole('alert').textContent).toBe('Use o formato #rrggbb.');
    expect(screen.getByText('Sem prévia')).toBeTruthy();
    expect(onChange).toHaveBeenCalledWith('#12');
  });

  it('vazio aceito mostra a cor do harness', () => {
    render(<Harness start="" allowEmpty />);
    expect(text().getAttribute('aria-invalid')).toBeNull();
    expect(screen.queryByRole('alert')).toBeNull();
    expect(screen.getByText('Vazio: usa a cor do harness')).toBeTruthy();
  });

  it('vazio sem allowEmpty é recusado', () => {
    render(<Harness start="" />);
    expect(text().getAttribute('aria-invalid')).toBe('true');
  });

  it('mostra o erro vindo de fora', () => {
    render(<Harness start="#6d28d9" error="A CLI recusou a cor." />);
    expect(screen.getByRole('alert').textContent).toBe('A CLI recusou a cor.');
    expect(text().getAttribute('aria-invalid')).toBe('true');
  });

  it('o formato é #rrggbb', () => {
    expect(COLOR_PATTERN.test('#0E7490')).toBe(true);
    expect(COLOR_PATTERN.test('#0e749')).toBe(false);
    expect(COLOR_PATTERN.test('0e7490')).toBe(false);
  });
});
