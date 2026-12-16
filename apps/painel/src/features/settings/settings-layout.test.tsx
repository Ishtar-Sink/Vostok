import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { CatalogSetting } from '../../shared/api';
import { SETTINGS_FIXTURE } from './settings-fixture';
import { stubMatchMedia } from './match-media-stub';
import { SettingsLayout } from './settings-layout';
import { searchSettings, type SearchResult } from './settings-search';

vi.mock('./fields/setting-input', () => ({
  SettingInput: ({ setting }: { setting: CatalogSetting }) => <span data-testid="campo">{`${setting.chave}:${setting.tipo}`}</span>,
}));

function renderLayout(search: SearchResult | null = null) {
  return render(
    <SettingsLayout
      data={SETTINGS_FIXTURE}
      values={{}}
      errors={{}}
      changed={new Set()}
      group="Documentos finais"
      highlighted={null}
      advancedOpen={new Set()}
      panelAddress="127.0.0.1:4173"
      onGroupChange={() => {}}
      onToggleAdvanced={() => {}}
      onChange={() => {}}
      onUndo={() => {}}
      search={search}
      query=""
      onOpenResult={() => {}}
      onClearSearch={() => {}}
    />,
  );
}

beforeEach(() => stubMatchMedia(false));
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe('SettingsLayout', () => {
  it('entrega cada chave essencial da categoria ao campo do seu tipo', () => {
    renderLayout();
    expect(screen.getAllByTestId('campo').map((item) => item.textContent)).toEqual([
      'documents.embed_max_mb:numero',
      'documents.brand.name:texto',
      'documents.brand.primary:cor',
      'documents.cutoff_hour:texto',
    ]);
  });

  it('a lista de categorias vem depois do painel no HTML', () => {
    renderLayout();
    const painel = screen.getByRole('heading', { level: 2, name: 'Documentos finais' }).closest('section') as HTMLElement;
    const nav = screen.getByRole('navigation', { name: 'Categorias' });
    expect(painel.compareDocumentPosition(nav) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('a lista traz as nove categorias', () => {
    renderLayout();
    const nav = screen.getByRole('navigation', { name: 'Categorias' });
    expect(within(nav).getAllByRole('button').map((item) => SETTINGS_FIXTURE.categorias.some((categoria) => item.textContent?.startsWith(categoria.nome)))).toEqual(Array(9).fill(true));
  });

  it('a categoria aberta é a pedida por group', () => {
    renderLayout();
    expect(screen.getAllByRole('heading', { level: 2 }).map((item) => item.textContent)).toEqual(['Documentos finais']);
    const atual = within(screen.getByRole('navigation', { name: 'Categorias' })).getByRole('button', { name: /Documentos finais/ });
    expect(atual.getAttribute('aria-current')).toBe('page');
  });

  it('em tela larga a lista vem depois do conteúdo e em tela compacta vira pílulas antes do conteúdo', () => {
    renderLayout();
    let nav = screen.getByRole('navigation', { name: 'Categorias' });
    let painel = screen.getByRole('heading', { level: 2 }).closest('section') as HTMLElement;
    expect(painel.compareDocumentPosition(nav) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    cleanup();
    stubMatchMedia(true);
    renderLayout();
    nav = screen.getByRole('navigation', { name: 'Categorias' });
    painel = screen.getByRole('heading', { level: 2 }).closest('section') as HTMLElement;
    expect(nav.getAttribute('data-variant')).toBe('pills');
    expect(nav.compareDocumentPosition(painel) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('com resultado o painel da categoria dá lugar aos resultados', () => {
    renderLayout(searchSettings(SETTINGS_FIXTURE, 'rodadas'));
    expect(screen.getByRole('button', { name: 'Abrir a categoria' })).toBeTruthy();
    expect(screen.queryByRole('heading', { level: 2, name: 'Painel e projeto' })).toBeNull();
  });
});
