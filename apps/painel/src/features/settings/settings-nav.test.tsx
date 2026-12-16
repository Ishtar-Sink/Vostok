import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { SETTINGS_FIXTURE } from './settings-fixture';
import { groupsOf } from './settings-fields';
import { SettingsNav } from './settings-nav';
import type { CategoryMark } from './settings-marks';

afterEach(cleanup);

const GROUPS = groupsOf(SETTINGS_FIXTURE);
const NONE: CategoryMark = { changed: false, error: false };

function show(
  current = 'Condução',
  marks: Record<string, CategoryMark> = {},
  onSelect: (name: string) => void = () => {},
  extra: { counts?: Record<string, number>; variant?: 'list' | 'pills' } = {},
) {
  return render(<SettingsNav groups={GROUPS} current={current} marks={marks} onSelect={onSelect} {...extra} />);
}

const COUNTS = Object.fromEntries(GROUPS.map((group) => [group.name, group.name === 'Revisões' ? 3 : 0]));

function buttonOf(name: string): HTMLElement {
  const nav = screen.getByRole('navigation', { name: 'Categorias' });
  const found = within(nav).getAllByRole('button').find((button) => button.textContent?.startsWith(name));
  if (!found) throw new Error(`Sem botão para ${name}`);
  return found;
}

describe('SettingsNav', () => {
  it('é um nav com nome próprio, com o nome e o resumo de cada categoria', () => {
    show();
    const nav = screen.getByRole('navigation', { name: 'Categorias' });
    const buttons = within(nav).getAllByRole('button');
    expect(buttons).toHaveLength(9);
    expect(buttons[0]?.textContent).toBe('Painel e projetoPorta, ferramenta de IA');
    expect(buttons.map((button) => button.textContent)).toEqual(GROUPS.map((group) => `${group.name}${group.summary}`));
    expect(within(nav).queryAllByRole('heading')).toHaveLength(0);
  });

  it('marca com aria-current a categoria aberta e só ela', () => {
    show('Condução');
    const nav = screen.getByRole('navigation', { name: 'Categorias' });
    const current = nav.querySelectorAll('[aria-current]');
    expect(current).toHaveLength(1);
    expect(current[0]).toBe(buttonOf('Condução'));
    expect(current[0]?.getAttribute('aria-current')).toBe('page');
  });

  it('põe o ponto roxo na categoria com mudança e o vermelho na com erro, com o nome para o leitor de tela', () => {
    show('Condução', {
      'Condução': { changed: true, error: false },
      'Memória e contexto': { changed: true, error: true },
      'Revisões': NONE,
    });
    const changed = within(buttonOf('Condução')).getByRole('img', { name: 'Com mudanças não salvas' });
    expect(changed.getAttribute('data-tone')).toBe('primary');
    const error = within(buttonOf('Memória e contexto')).getByRole('img', { name: 'Com erro' });
    expect(error.getAttribute('data-tone')).toBe('danger');
    expect(within(buttonOf('Memória e contexto')).queryByRole('img', { name: 'Com mudanças não salvas' })).toBeNull();
    expect(within(buttonOf('Revisões')).queryByRole('img')).toBeNull();
  });

  it('o clique numa categoria chama onSelect com o nome dela', () => {
    const onSelect = vi.fn();
    show('Condução', {}, onSelect);
    fireEvent.click(buttonOf('Evidências'));
    expect(onSelect).toHaveBeenCalledWith('Evidências');
  });

  it('na busca mostra a contagem de cada categoria e esmaece a sem resultado', () => {
    show('Condução', {}, () => {}, { counts: COUNTS });
    expect(buttonOf('Revisões').textContent).toContain('3');
    expect(buttonOf('Revisões').getAttribute('data-empty')).toBeNull();
    expect(buttonOf('Execução').getAttribute('data-empty')).toBe('true');
    expect(buttonOf('Condução').getAttribute('data-empty')).toBe('true');
  });

  it('na busca nenhuma categoria é a atual', () => {
    show('Condução', {}, () => {}, { counts: COUNTS });
    expect(screen.getByRole('navigation', { name: 'Categorias' }).querySelectorAll('[aria-current]')).toHaveLength(0);
  });

  it('na busca clicar numa categoria com resultado chama onSelect e numa sem resultado não chama', () => {
    const onSelect = vi.fn();
    show('Condução', {}, onSelect, { counts: COUNTS });
    fireEvent.click(buttonOf('Execução'));
    expect(onSelect).not.toHaveBeenCalled();
    fireEvent.click(buttonOf('Revisões'));
    expect(onSelect).toHaveBeenCalledWith('Revisões');
  });

  it('em pílulas a lista é uma faixa com o ponto e a contagem dentro da pílula', () => {
    show('Condução', { 'Revisões': { changed: true, error: false } }, () => {}, { counts: COUNTS, variant: 'pills' });
    const nav = screen.getByRole('navigation', { name: 'Categorias' });
    expect(nav.getAttribute('data-variant')).toBe('pills');
    expect(nav.querySelector('[class*="summary"]')).toBeNull();
    expect(within(buttonOf('Revisões')).getByRole('img', { name: 'Com mudanças não salvas' })).toBeTruthy();
    expect(buttonOf('Revisões').textContent).toContain('3');
  });

  it('em pílulas a categoria aberta é rolada para o centro da faixa', () => {
    const offsets = vi.spyOn(HTMLElement.prototype, 'offsetLeft', 'get').mockReturnValue(400);
    const widths = vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(120);
    const client = vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(360);
    show('Condução', {}, () => {}, { variant: 'pills' });
    expect(screen.getByRole('navigation', { name: 'Categorias' }).scrollLeft).toBe(280);
    offsets.mockRestore();
    widths.mockRestore();
    client.mockRestore();
  });
});
