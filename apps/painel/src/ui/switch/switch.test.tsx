import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Switch } from './switch';
import css from './switch.module.css?raw';

afterEach(cleanup);

describe('Switch', () => {
  it('é um switch com o rótulo como nome', () => {
    render(<Switch label="Ativo" checked={false} onCheckedChange={() => {}} />);
    expect(screen.getByRole('switch', { name: 'Ativo' })).toBeTruthy();
  });

  it('clique chama onCheckedChange com o estado oposto', async () => {
    const user = userEvent.setup();
    const onCheckedChange = vi.fn();
    const { rerender } = render(<Switch label="Ativo" checked={false} onCheckedChange={onCheckedChange} />);
    await user.click(screen.getByRole('switch', { name: 'Ativo' }));
    expect(onCheckedChange).toHaveBeenLastCalledWith(true);
    rerender(<Switch label="Ativo" checked onCheckedChange={onCheckedChange} />);
    await user.click(screen.getByRole('switch', { name: 'Ativo' }));
    expect(onCheckedChange).toHaveBeenLastCalledWith(false);
  });

  it('Espaço e Enter alternam', async () => {
    const user = userEvent.setup();
    const onCheckedChange = vi.fn();
    render(<Switch label="Ativo" checked={false} onCheckedChange={onCheckedChange} />);
    screen.getByRole('switch', { name: 'Ativo' }).focus();
    await user.keyboard(' ');
    await user.keyboard('{Enter}');
    expect(onCheckedChange).toHaveBeenCalledTimes(2);
  });

  it('onClick que cancela o evento impede a troca', async () => {
    const user = userEvent.setup();
    const onCheckedChange = vi.fn();
    render(
      <Switch
        label="Ativo"
        checked={false}
        onCheckedChange={onCheckedChange}
        onClick={(evento) => evento.preventDefault()}
      />,
    );
    await user.click(screen.getByRole('switch', { name: 'Ativo' }));
    expect(onCheckedChange).not.toHaveBeenCalled();
  });

  it('desabilitado não chama e tem o estado', async () => {
    const user = userEvent.setup();
    const onCheckedChange = vi.fn();
    render(<Switch label="Ativo" checked={false} disabled onCheckedChange={onCheckedChange} />);
    const botao = screen.getByRole('switch', { name: 'Ativo' }) as HTMLButtonElement;
    await user.click(botao);
    expect(botao.disabled).toBe(true);
    expect(onCheckedChange).not.toHaveBeenCalled();
  });

  it('help liga o texto por aria-describedby', () => {
    render(<Switch label="Ativo" help="Liga o recurso" checked onCheckedChange={() => {}} />);
    const id = screen.getByRole('switch', { name: 'Ativo' }).getAttribute('aria-describedby');
    expect(id).toBeTruthy();
    expect(document.getElementById(id as string)?.textContent).toBe('Liga o recurso');
  });

  it('o estilo desabilitado existe', () => {
    expect(css).toMatch(/\.root:disabled\s*\{[^}]*cursor:\s*not-allowed/);
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <Switch label="Ativo" help="Liga o recurso" checked onCheckedChange={() => {}} />
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
