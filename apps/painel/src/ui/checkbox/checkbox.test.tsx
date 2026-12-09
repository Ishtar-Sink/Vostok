import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Checkbox } from './checkbox';

afterEach(cleanup);

describe('Checkbox', () => {
  it('liga o rótulo à caixa', () => {
    render(<Checkbox label="Aceito" />);
    expect(screen.getByRole('checkbox', { name: 'Aceito' })).toBeTruthy();
  });

  it('clique entrega o evento nativo', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Checkbox label="Aceito" onChange={onChange} />);
    await user.click(screen.getByRole('checkbox', { name: 'Aceito' }));
    expect(onChange.mock.calls[0][0].target.checked).toBe(true);
  });

  it('a barra de espaço marca a caixa', async () => {
    const user = userEvent.setup();
    render(<Checkbox label="Aceito" />);
    const caixa = screen.getByRole('checkbox', { name: 'Aceito' }) as HTMLInputElement;
    caixa.focus();
    await user.keyboard(' ');
    expect(caixa.checked).toBe(true);
  });

  it('funciona sem estado de fora com defaultChecked', () => {
    render(<Checkbox label="Aceito" defaultChecked />);
    expect((screen.getByRole('checkbox', { name: 'Aceito' }) as HTMLInputElement).checked).toBe(true);
  });

  it('className e atributos vão para o input', () => {
    render(<Checkbox label="Aceito" className="extra" data-x="1" />);
    const caixa = screen.getByRole('checkbox', { name: 'Aceito' });
    expect(caixa.className).toMatch(/extra/);
    expect(caixa.getAttribute('data-x')).toBe('1');
  });

  it('desabilitada não muda', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Checkbox label="Aceito" disabled onChange={onChange} />);
    await user.click(screen.getByRole('checkbox', { name: 'Aceito' }));
    expect(onChange).not.toHaveBeenCalled();
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <Checkbox label="Aceito" />
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
