import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CatalogSetting } from '../../shared/api';
import { SETTINGS_FIXTURE } from './settings-fixture';
import { SettingsLayout } from './settings-layout';

vi.mock('./fields/setting-input', () => ({
  SettingInput: ({ setting }: { setting: CatalogSetting }) => <span data-testid="campo">{`${setting.chave}:${setting.tipo}`}</span>,
}));

function renderLayout() {
  render(
    <SettingsLayout data={SETTINGS_FIXTURE} values={{}} errors={{}} group="Documentos finais" highlighted={null} onGroupChange={() => {}} onChange={() => {}} />,
  );
}

afterEach(cleanup);

describe('SettingsLayout', () => {
  it('entrega cada chave do grupo ao campo do seu tipo', () => {
    renderLayout();
    expect(screen.getAllByTestId('campo').map((item) => item.textContent)).toEqual([
      'documents.embed_max_mb:numero',
      'documents.brand.name:texto',
      'documents.brand.primary:cor',
      'documents.font.display:texto',
    ]);
  });

  it('a lista de grupos mostra só os nomes, sem contagem', () => {
    renderLayout();
    const nav = screen.getByRole('navigation', { name: 'Grupos de configuração' });
    const labels = within(nav).getAllByRole('button').map((item) => item.textContent);
    expect(labels).toEqual(['Agentes e modelos', 'Revisões', 'Condução', 'Execução', 'Documentos finais', 'Memória e contexto', 'Pastas e formato']);
    expect(labels.some((label) => /\d/.test(label ?? ''))).toBe(false);
  });

  it('os grupos são botões do Button, com o grupo atual marcado', () => {
    renderLayout();
    const atual = within(screen.getByRole('navigation', { name: 'Grupos de configuração' })).getByRole('button', { name: /Documentos finais/ });
    expect(atual.getAttribute('aria-current')).toBe('true');
    expect(atual.className).toMatch(/root/);
  });

  it('o grupo e a lista de grupos são cartões lado a lado', () => {
    renderLayout();
    const nav = screen.getByRole('navigation', { name: 'Grupos de configuração' });
    const lista = nav.closest('section') as HTMLElement;
    expect(within(lista).getByRole('heading', { level: 2, name: 'Grupos' })).toBeTruthy();
    const atual = screen.getByRole('heading', { level: 2, name: 'Documentos finais' }).closest('section');
    expect(atual).toBeTruthy();
    expect(atual).not.toBe(lista);
  });
});
