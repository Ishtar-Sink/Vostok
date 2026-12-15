import { afterEach, describe, expect, it, vi } from 'vitest';
import axe from 'axe-core';
import css from './toast.module.css?raw';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { Toast, ToastRegion } from './toast';

afterEach(cleanup);

async function violacoes(container: HTMLElement) {
  const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
  return resultado.violations.map((violacao) => violacao.id);
}

describe('Toast', () => {
  it('não tem violação de acessibilidade no axe', async () => {
    const { container } = render(
      <ToastRegion>
        <Toast tone="success">Salvo</Toast>
      </ToastRegion>,
    );
    expect(await violacoes(container)).toEqual([]);
  });

  it('anuncia com aria-live polite', () => {
    const { container } = render(
      <ToastRegion>
        <Toast>Salvo</Toast>
      </ToastRegion>,
    );
    expect(container.querySelector('[aria-live="polite"]')?.contains(screen.getByText('Salvo'))).toBe(true);
  });

  it('usa o fundo suave do tom', () => {
    for (const tone of ['success', 'warning', 'danger', 'info']) {
      expect(css).toMatch(
        new RegExp(`\\.${tone}\\s*\\{[^}]*background:\\s*var\\(--${tone}-soft\\)`),
      );
    }
    render(<Toast tone="danger">Falhou</Toast>);
    expect(screen.getByText('Falhou').closest('div')?.className).toMatch(/danger/);
  });

  it('marca o tom com ícone e nome oculto, não só com a cor', () => {
    const names = { info: 'Informação', success: 'Sucesso', warning: 'Atenção', danger: 'Erro' };
    for (const [tone, name] of Object.entries(names) as [keyof typeof names, string][]) {
      const view = render(
        <Toast tone={tone} data-testid="aviso">
          Salvo
        </Toast>,
      );
      const root = screen.getByTestId('aviso');
      const icon = root.querySelector('svg');
      expect(icon?.getAttribute('aria-hidden')).toBe('true');
      expect(root.textContent).toContain(`${name}: Salvo`);
      view.unmount();
    }
  });

  it('aceita outro nome de tom', () => {
    render(
      <Toast tone="success" toneLabel="Done" data-testid="aviso">
        Salvo
      </Toast>,
    );
    expect(screen.getByTestId('aviso').textContent).toContain('Done: Salvo');
  });

  it('repassa className, style e atributos data à raiz', () => {
    render(
      <ToastRegion className="r" style={{ marginTop: '4px' }} data-testid="regiao" aria-live="off">
        <Toast className="t" style={{ marginTop: '8px' }} data-testid="aviso">
          Salvo
        </Toast>
      </ToastRegion>,
    );
    const region = screen.getByTestId('regiao');
    expect(region.className).toContain('r');
    expect(region.style.marginTop).toBe('4px');
    expect(region.getAttribute('aria-live')).toBe('polite');
    const toast = screen.getByTestId('aviso');
    expect(toast.className).toContain('t');
    expect(toast.style.marginTop).toBe('8px');
  });

  it('o botão de fechar só existe com onDismiss', () => {
    const onDismiss = vi.fn();
    const { rerender } = render(<Toast>Salvo</Toast>);
    expect(screen.queryByRole('button')).toBeNull();
    rerender(<Toast onDismiss={onDismiss}>Salvo</Toast>);
    fireEvent.click(screen.getByRole('button', { name: 'Fechar aviso' }));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });
});
