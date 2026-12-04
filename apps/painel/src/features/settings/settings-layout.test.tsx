import { cleanup, render, screen, within } from '@testing-library/preact';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CatalogSetting } from '../../shared/api';
import { SETTINGS_FIXTURE } from './settings-fixture';
import { SettingsLayout } from './settings-layout';

vi.mock('./fields/setting-input', () => ({
  SettingInput: ({ setting }: { setting: CatalogSetting }) => <span data-testid="campo">{`${setting.chave}:${setting.tipo}`}</span>,
}));

function renderLayout() {
  render(
    <SettingsLayout data={SETTINGS_FIXTURE} values={{}} errors={{}} group="Tema" highlighted={null} onGroupChange={() => {}} onChange={() => {}} />,
  );
}

afterEach(cleanup);

describe('SettingsLayout', () => {
  it('entrega cada chave do grupo ao campo do seu tipo', () => {
    renderLayout();
    expect(screen.getAllByTestId('campo').map((item) => item.textContent)).toEqual([
      'documents.brand.name:texto',
      'documents.brand.primary:cor',
      'documents.font.display:texto',
    ]);
  });

  it('a lista de grupos mostra só os nomes, sem contagem', () => {
    renderLayout();
    const nav = screen.getByRole('navigation', { name: 'Grupos de configuração' });
    const labels = within(nav).getAllByRole('button').map((item) => item.textContent);
    expect(labels).toEqual(['Autonomia', 'Revisões', 'Tarefas', 'Documentos', 'Tema', 'Specs', 'Modelos', 'Memória']);
    expect(labels.some((label) => /\d/.test(label ?? ''))).toBe(false);
  });
});
