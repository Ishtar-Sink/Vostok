import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { WorkControls } from './work-controls';
import frameCss from './work-frame.module.css?raw';

afterEach(() => {
  cleanup();
  history.replaceState(null, '', '/');
});

const COUNTS = { andamento: 8, rascunhos: 2, arquivadas: 5, todas: 15 };
const show = (over: Partial<WorkParams> = {}, onSearch = vi.fn()) =>
  render(<WorkControls params={{ ...DEFAULT_WORK_PARAMS, ...over }} counts={COUNTS} onSearch={onSearch} />);
const vista = () => within(screen.getByRole('navigation', { name: 'Vista' }));

describe('WorkControls', () => {
  it('a vista tem rótulo visível como o nível e a barra alinha os controles por baixo', () => {
    show();
    expect(screen.getByText('Vista').getAttribute('aria-hidden')).toBe('true');
    expect(screen.getByText('Nível')).toBeTruthy();
    expect(frameCss).toMatch(/\.bar \{[^}]*align-items: end/);
    expect(frameCss).toMatch(/\.seg a \{[^}]*min-height: var\(--tap-min\)/);
  });

  it('a vista é um grupo de links do mesmo /trabalho com a vista atual marcada', () => {
    show();
    expect(vista().getByRole('link', { name: 'Árvore' }).getAttribute('href')).toBe('/trabalho');
    expect(vista().getByRole('link', { name: 'Lista' }).getAttribute('href')).toBe('/trabalho?vista=lista');
    expect(vista().getByRole('link', { name: 'Quadro' }).getAttribute('href')).toBe('/trabalho?vista=quadro');
    expect(vista().getAllByRole('link').map((link) => link.getAttribute('aria-current'))).toEqual(['page', null, null]);
    cleanup();
    show({ view: 'lista', level: 'tarefas' });
    expect(vista().getAllByRole('link').map((link) => link.getAttribute('href'))).toEqual([
      '/trabalho?nivel=tarefas',
      '/trabalho?vista=lista&nivel=tarefas',
      '/trabalho?vista=quadro&nivel=tarefas',
    ]);
  });

  it('o estado tem quatro botões com a contagem e Em andamento marcado', () => {
    show();
    const buttons = within(screen.getByRole('group', { name: 'Estado' })).getAllByRole('button');
    expect(buttons.map((button) => button.textContent)).toEqual(['Em andamento (8)', 'Rascunhos (2)', 'Arquivadas (5)', 'Todas (15)']);
    expect(buttons.map((button) => button.getAttribute('aria-pressed'))).toEqual(['true', 'false', 'false', 'false']);
    fireEvent.click(screen.getByRole('button', { name: 'Arquivadas (5)' }));
    expect(location.search).toBe('?estado=arquivadas');
  });

  it('o nível troca entre Specs e Tarefas', () => {
    show();
    expect((screen.getByRole('radio', { name: 'Specs' }) as HTMLInputElement).checked).toBe(true);
    fireEvent.click(screen.getByRole('radio', { name: 'Tarefas' }));
    expect(location.search).toBe('?nivel=tarefas');
  });

  it('Com pendência liga e desliga', () => {
    show();
    const control = screen.getByRole('switch', { name: 'Com pendência' });
    expect(control.getAttribute('aria-checked')).toBe('false');
    fireEvent.click(control);
    expect(location.search).toBe('?pendencia=1');
  });

  it('a busca devolve o texto digitado', () => {
    const onSearch = vi.fn();
    show({}, onSearch);
    fireEvent.change(screen.getByRole('searchbox', { name: 'Buscar por ID ou título' }), { target: { value: 'abc' } });
    expect(onSearch).toHaveBeenCalledWith('abc');
  });

  it('a largura flexível da busca fica no invólucro, não no input (senão vira altura)', () => {
    show();
    const input = screen.getByRole('searchbox', { name: 'Buscar por ID ou título' });
    expect(input.className).not.toMatch(/find/);
    expect(input.parentElement?.parentElement?.className).toMatch(/find/);
  });

  it('a busca fica na linha da Vista e do Nível, depois deles', () => {
    show();
    const row = screen.getByRole('navigation', { name: 'Vista' }).parentElement?.parentElement as HTMLElement;
    const inRow = within(row);
    const level = inRow.getByRole('radiogroup', { name: 'Nível' });
    const search = inRow.getByRole('searchbox', { name: 'Buscar por ID ou título' });
    expect(level.compareDocumentPosition(search) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(inRow.queryByRole('group', { name: 'Estado' })).toBeNull();
    expect(inRow.queryByRole('switch')).toBeNull();
    const find = /\.find \{([^}]*)\}/.exec(frameCss)?.[1] ?? '';
    expect(find).toMatch(/flex: 1 1 160px/);
    expect(find).not.toMatch(/max-width/);
  });

  it('a busca tem rótulo curto e o texto completo dentro do campo', () => {
    show();
    expect(screen.getByText('Buscar')).toBeTruthy();
    expect(screen.getByRole('searchbox', { name: 'Buscar por ID ou título' }).getAttribute('placeholder')).toBe('Buscar por ID ou título');
  });

  it('trocar um controle guarda os outros filtros', () => {
    show({ view: 'lista', level: 'tarefas', state: 'todas', pending: true, search: 'x' });
    fireEvent.click(screen.getByRole('button', { name: 'Rascunhos (2)' }));
    expect(location.search).toBe('?vista=lista&nivel=tarefas&estado=rascunhos&pendencia=1&busca=x');
  });

  it('a busca mostra que vale em todos os estados', () => {
    show();
    expect(screen.queryByText('Busca em todos os estados')).toBeNull();
    cleanup();
    show({ search: 'abc' });
    expect(screen.getByText('Busca em todos os estados')).toBeTruthy();
  });

  it('não tem Nova tarefa, Opções do quadro nem o aviso de só leitura', () => {
    show();
    expect(screen.queryByText(/Nova tarefa|Opções do quadro|só lê/)).toBeNull();
  });
});
