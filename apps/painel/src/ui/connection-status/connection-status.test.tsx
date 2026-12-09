import { render, screen, cleanup } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { createRef } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  CircleAlertIcon,
  CloudCheckIcon,
  RefreshIcon,
  WifiOffIcon,
} from '../icons/interface-icons';
import { ConnectionStatus } from './connection-status';
import { STATE_CONFIG } from './connection-status.constants';
import styles from './connection-status.module.css';

const NOW = 1_700_000_000_000;
const now = () => NOW;

afterEach(cleanup);

describe('ConnectionStatus', () => {
  it.each([
    ['offline', 'Offline'],
    ['syncing', 'Sincronizando'],
    ['synced', 'Tudo sincronizado'],
    ['error', 'Falha ao sincronizar'],
  ] as const)('estado %s mostra o texto e a classe do estado', (state, text) => {
    const { container } = render(<ConnectionStatus state={state} />);
    expect(screen.getByRole('status').textContent).toBe(text);
    expect((container.firstElementChild as HTMLElement).classList.contains(styles[state] as string)).toBe(true);
  });

  it('STATE_CONFIG mapeia cada estado ao tom e ao ícone', () => {
    expect(STATE_CONFIG).toEqual({
      offline: { icon: WifiOffIcon, tone: 'warning' },
      syncing: { icon: RefreshIcon, tone: 'info' },
      synced: { icon: CloudCheckIcon, tone: 'success' },
      error: { icon: CircleAlertIcon, tone: 'danger' },
    });
  });

  it('online não renderiza nada no chip e mostra Online no detail', () => {
    const { container, rerender } = render(<ConnectionStatus state="online" />);
    expect(container.firstChild).toBeNull();
    rerender(<ConnectionStatus state="online" variant="detail" />);
    expect(screen.getByRole('status').textContent).toBe('Online');
  });

  it('labels sobrescreve os textos', () => {
    render(<ConnectionStatus state="offline" labels={{ offline: 'Sem rede' }} />);
    expect(screen.getByRole('status').textContent).toBe('Sem rede');
  });

  it('syncing com progress mostra Sincronizando 2 de 5 fora da região viva', () => {
    render(<ConnectionStatus state="syncing" progress={{ done: 2, total: 5 }} />);
    expect(screen.getByRole('status').textContent).toBe('Sincronizando');
    expect(screen.getByText('Sincronizando 2 de 5')).not.toBeNull();
  });

  it('syncing com total zero usa o texto sem progresso', () => {
    render(<ConnectionStatus state="syncing" progress={{ done: 0, total: 0 }} />);
    expect(screen.queryByText(/ de /)).toBeNull();
  });

  it('pending mostra 3 na fila fora da região viva', () => {
    render(<ConnectionStatus state="offline" pending={3} />);
    expect(screen.getByText('3 na fila')).not.toBeNull();
    expect(screen.getByRole('status').textContent).toBe('Offline');
  });

  it('synced com lastSyncedAt mostra o tempo relativo do now injetado', () => {
    const { rerender } = render(
      <ConnectionStatus state="synced" lastSyncedAt={NOW - 120000} now={now} />,
    );
    expect(screen.getByText(/há 2 minutos/)).not.toBeNull();
    rerender(<ConnectionStatus state="synced" lastSyncedAt={NOW + 60000} now={now} />);
    expect(screen.getByText(/agora/)).not.toBeNull();
  });

  it('locale en muda o tempo relativo', () => {
    render(<ConnectionStatus state="synced" lastSyncedAt={NOW - 120000} now={now} locale="en" />);
    expect(screen.getByText(/2 minutes ago/)).not.toBeNull();
  });

  it('lastSyncedAt é ignorado fora de synced', () => {
    render(<ConnectionStatus state="offline" lastSyncedAt={NOW - 120000} now={now} />);
    expect(screen.queryByText(/há 2 minutos/)).toBeNull();
  });

  it('com action, a caixa vira um botão com o rótulo no fim, e clicar e Enter chamam onAction', async () => {
    const user = userEvent.setup();
    const onAction = vi.fn();
    render(<ConnectionStatus state="error" action={{ label: 'Tentar de novo', onAction }} />);
    const button = screen.getByRole('button', { name: /Tentar de novo/ });
    await user.click(button);
    button.focus();
    expect(document.activeElement).toBe(button);
    await user.keyboard('{Enter}');
    expect(onAction).toHaveBeenCalledTimes(2);
  });

  it('repassa className, atributos e ref', () => {
    const ref = createRef<HTMLDivElement>();
    const { container } = render(
      <ConnectionStatus state="offline" className="extra" data-teste="x" ref={ref} />,
    );
    const root = container.firstElementChild as HTMLElement;
    expect(root.classList.contains('extra')).toBe(true);
    expect(root.getAttribute('data-teste')).toBe('x');
    expect(ref.current).toBe(root);
  });

  it.each(['offline', 'syncing', 'error'] as const)('estado %s passa no axe', async (state) => {
    const { container } = render(<ConnectionStatus state={state} />);
    const { violations } = await axe.run(container);
    expect(violations).toEqual([]);
  });
});
