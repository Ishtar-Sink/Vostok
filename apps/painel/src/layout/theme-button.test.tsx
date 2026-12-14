import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ThemeButton } from './theme-button';

afterEach(cleanup);

describe('ThemeButton', () => {
  it('no tema claro oferece o escuro e chama onThemeChange com dark', async () => {
    const onThemeChange = vi.fn();
    render(<ThemeButton theme="light" onThemeChange={onThemeChange} />);
    await userEvent.setup().click(screen.getByRole('button', { name: 'Usar o tema escuro' }));
    expect(onThemeChange).toHaveBeenCalledWith('dark');
  });

  it('no tema escuro oferece o claro e chama onThemeChange com light', async () => {
    const onThemeChange = vi.fn();
    render(<ThemeButton theme="dark" onThemeChange={onThemeChange} />);
    await userEvent.setup().click(screen.getByRole('button', { name: 'Usar o tema claro' }));
    expect(onThemeChange).toHaveBeenCalledWith('light');
  });

  it('é um botão só, sem menu', () => {
    render(<ThemeButton theme="light" onThemeChange={vi.fn()} />);
    expect(screen.getAllByRole('button')).toHaveLength(1);
    expect(screen.getByRole('button').getAttribute('aria-haspopup')).toBeNull();
  });
});
