import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { BarState } from './settings-bar-state';
import { SettingsSaveBar } from './settings-savebar';

afterEach(cleanup);

function show(state: BarState, extra: { onJump?: () => void } = {}) {
  return render(<SettingsSaveBar state={state} onDiscard={() => {}} onSave={() => {}} onJump={extra.onJump ?? (() => {})} onReload={() => {}} />);
}

const discard = () => screen.getByRole('button', { name: 'Descartar' }) as HTMLButtonElement;
const saveButton = () => screen.getByRole('button', { name: /^Salv/ }) as HTMLButtonElement;

const CASES: Array<[string, BarState, string, boolean, boolean]> = [
  ['idle', { kind: 'idle', discard: false, save: false }, 'Nenhuma mudança.', true, true],
  ['changes', { kind: 'changes', count: 3, categories: ['Painel e projeto', 'Condução'], structural: 1, discard: true, save: true }, '3 mudanças em Painel e projeto, Condução · 1 estrutural', false, false],
  ['invalid', { kind: 'invalid', fields: 1, discard: true, save: false }, '1 campo com erro. Corrija para salvar.Ir ao campo', false, true],
  ['saving', { kind: 'saving', count: 3, discard: false, save: false }, 'Salvando 3 mudanças…', true, true],
  ['saved', { kind: 'saved', files: ['main.yml', 'autonomy.yml'], discard: false, save: false }, 'Salvo em vostok/config/main.yml e autonomy.yml.', true, true],
  ['refused', { kind: 'refused', text: 'Sessão inválida.', conflict: false, canJump: false, discard: true, save: true }, 'Sessão inválida.', false, false],
];

describe('SettingsSaveBar', () => {
  it.each(CASES)('mostra o texto e os botões de cada estado: %s', (_name, state, text, discardOff, saveOff) => {
    show(state);
    const region = screen.getByRole(state.kind === 'invalid' || state.kind === 'refused' ? 'alert' : 'status');
    expect(region.textContent).toBe(text);
    expect(discard().disabled).toBe(discardOff);
    expect(saveButton().disabled).toBe(saveOff);
  });

  it('Ir ao campo chama a ação', () => {
    const onJump = vi.fn();
    show({ kind: 'invalid', fields: 2, discard: true, save: false }, { onJump });
    fireEvent.click(screen.getByRole('button', { name: 'Ir ao campo' }));
    expect(onJump).toHaveBeenCalledTimes(1);
  });

  it('Recarregar aparece só no conflito', () => {
    show({ kind: 'refused', text: 'x', conflict: true, canJump: false, discard: true, save: true });
    expect(screen.getByRole('button', { name: 'Recarregar' })).toBeTruthy();
    cleanup();
    show({ kind: 'refused', text: 'x', conflict: false, canJump: false, discard: true, save: true });
    expect(screen.queryByRole('button', { name: 'Recarregar' })).toBeNull();
  });

  it('o texto de erro e de recusa é um alerta e os outros são status', () => {
    show({ kind: 'invalid', fields: 1, discard: true, save: false });
    expect(screen.getByRole('alert')).toBeTruthy();
    cleanup();
    show({ kind: 'refused', text: 'x', conflict: false, canJump: false, discard: true, save: true });
    expect(screen.getByRole('alert')).toBeTruthy();
    cleanup();
    show({ kind: 'idle', discard: false, save: false });
    expect(screen.getByRole('status')).toBeTruthy();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('Salvar mostra Salvando… e fica ocupado no estado salvando', () => {
    show({ kind: 'saving', count: 1, discard: false, save: false });
    const button = screen.getByRole('button', { name: 'Salvando…' });
    expect(button.getAttribute('aria-busy')).toBe('true');
  });
});
