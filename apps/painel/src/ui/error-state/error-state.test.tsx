import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ErrorState } from './error-state';

afterEach(cleanup);

describe('ErrorState', () => {
  it('é um alerta com título e descrição', () => {
    render(<ErrorState title="Falhou" description="Detalhe" />);
    const alert = screen.getByRole('alert');
    expect(alert.textContent).toContain('Falhou');
    expect(alert.textContent).toContain('Detalhe');
  });

  it('sem título usa o texto padrão', () => {
    render(<ErrorState />);
    expect(screen.getByText('Não foi possível carregar.')).toBeTruthy();
  });

  it('o botão só aparece com onRetry e tem o texto padrão', () => {
    const { unmount } = render(<ErrorState />);
    expect(screen.queryByRole('button')).toBeNull();
    unmount();
    render(<ErrorState onRetry={() => undefined} />);
    expect(screen.getByRole('button', { name: 'Tentar de novo' })).toBeTruthy();
  });

  it('retryLabel muda o nome do botão', () => {
    render(<ErrorState onRetry={() => undefined} retryLabel="Recarregar" />);
    expect(screen.getByRole('button', { name: 'Recarregar' })).toBeTruthy();
  });

  it('Enter no botão chama onRetry', async () => {
    const onRetry = vi.fn();
    const user = userEvent.setup();
    render(<ErrorState onRetry={onRetry} />);
    screen.getByRole('button', { name: 'Tentar de novo' }).focus();
    await user.keyboard('{Enter}');
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it('className e atributos vão para o alerta', () => {
    render(<ErrorState className="extra" data-x="1" />);
    const alert = screen.getByRole('alert');
    expect(alert.className).toMatch(/extra/);
    expect(alert.getAttribute('data-x')).toBe('1');
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <ErrorState title="Falhou" description="Detalhe" onRetry={() => undefined} />
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
