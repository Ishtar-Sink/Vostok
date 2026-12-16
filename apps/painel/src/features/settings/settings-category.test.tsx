import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { groupsOf } from './settings-fields';
import { SETTINGS_FIXTURE } from './settings-fixture';
import { SettingsCategory } from './settings-category';

beforeAll(() => {
  Element.prototype.scrollIntoView = vi.fn();
});
afterEach(cleanup);

const PANEL_NOTE = 'Vale na próxima vez que o painel abrir. Agora ele está em 127.0.0.1:4173.';

function show(name: string, extra: { advancedOpen?: boolean; onToggleAdvanced?: (nome: string) => void } = {}) {
  const group = groupsOf(SETTINGS_FIXTURE).find((item) => item.name === name);
  if (!group) throw new Error(`Sem categoria ${name}`);
  return render(
    <SettingsCategory
      group={group}
      values={{}}
      errors={{}}
      changed={new Set()}
      highlighted={null}
      advancedOpen={extra.advancedOpen ?? false}
      panelAddress="127.0.0.1:4173"
      onToggleAdvanced={extra.onToggleAdvanced ?? (() => {})}
      onChange={() => {}}
      onUndo={() => {}}
    />,
  );
}

describe('SettingsCategory', () => {
  it('o cabeçalho traz o nome da categoria e o resumo', () => {
    show('Condução');
    expect(screen.getByRole('heading', { level: 2, name: 'Condução' })).toBeTruthy();
    expect(screen.getByText('Aval, push, release')).toBeTruthy();
  });

  it('mostra as essenciais à vista e o Avançado recolhido no pé, com a contagem e os subgrupos', () => {
    show('Condução');
    expect(screen.getByRole('spinbutton', { name: 'Limite de decisões' })).toBeTruthy();
    const toggle = screen.getByRole('button', { name: /Avançado/ });
    expect(within(toggle).getByText('3')).toBeTruthy();
    expect(within(toggle).getByText('Voltas · Aval')).toBeTruthy();
    expect(document.getElementById('loops.limits.portao-repetido')).toBeNull();
    expect(document.getElementById('autonomy.checks')).toBeNull();
  });

  it('o botão do Avançado tem aria-expanded e aria-controls que acompanham o estado', () => {
    const onToggleAdvanced = vi.fn();
    show('Condução', { onToggleAdvanced });
    const toggle = screen.getByRole('button', { name: /Avançado/ });
    expect(toggle.getAttribute('aria-expanded')).toBe('false');
    fireEvent.click(toggle);
    expect(onToggleAdvanced).toHaveBeenCalledWith('Condução');
    cleanup();
    show('Condução', { advancedOpen: true });
    const open = screen.getByRole('button', { name: /Avançado/ });
    expect(open.getAttribute('aria-expanded')).toBe('true');
    expect(document.getElementById(open.getAttribute('aria-controls') ?? '')).not.toBeNull();
  });

  it('aberto, mostra as chaves em subgrupos com título', () => {
    show('Condução', { advancedOpen: true });
    const titles = screen.getAllByRole('heading', { level: 3 });
    expect(titles.map((title) => title.textContent)).toEqual(['Voltas', 'Aval']);
    const panel = document.getElementById('avancado-conducao') as HTMLElement;
    expect([...panel.querySelectorAll('[id]')].map((item) => item.id).filter((id) => /^(loops|autonomy)\./.test(id))).toEqual([
      'loops.limits.portao-repetido',
      'loops.brake_multiplier',
      'autonomy.checks',
    ]);
  });

  it('Pastas e formato abre só com a nota e o Avançado', () => {
    show('Pastas e formato');
    expect(screen.getByText(/Nada aqui é do dia a dia/)).toBeTruthy();
    expect(document.getElementById('tasks.change_subsection')).toBeNull();
    expect(screen.queryByRole('textbox')).toBeNull();
    const toggle = screen.getByRole('button', { name: /Avançado/ });
    expect(within(toggle).getByText('3')).toBeTruthy();
  });

  it('uma categoria com essenciais não mostra a nota de que nada é do dia a dia', () => {
    show('Condução');
    expect(screen.queryByText(/Nada aqui é do dia a dia/)).toBeNull();
  });

  it('a porta mostra a nota com o endereço atual', () => {
    show('Painel e projeto');
    expect(screen.getAllByText(PANEL_NOTE)).toHaveLength(1);
    expect((document.getElementById('main.panel_port') as HTMLElement).textContent).toContain(PANEL_NOTE);
    expect((document.getElementById('main.harness.tool') as HTMLElement).textContent).not.toContain('Vale na próxima vez');
  });
});
