import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CatalogSetting } from '../../shared/api';
import { SETTINGS_FIXTURE } from './settings-fixture';
import { SettingsResults } from './settings-results';
import { searchSettings } from './settings-search';

vi.mock('./fields/setting-input', () => ({
  SettingInput: ({ setting }: { setting: CatalogSetting }) => <span data-testid="campo">{setting.chave}</span>,
}));

afterEach(cleanup);

function show(query: string, handlers: { onOpen?: (c: string, k: string | null) => void; onClear?: () => void } = {}) {
  return render(
    <SettingsResults
      result={searchSettings(SETTINGS_FIXTURE, query)}
      query={query}
      values={{}}
      errors={{}}
      changed={new Set()}
      highlighted={null}
      panelAddress="127.0.0.1:4173"
      onOpen={handlers.onOpen ?? vi.fn()}
      onClear={handlers.onClear ?? vi.fn()}
      onChange={vi.fn()}
      onUndo={vi.fn()}
    />,
  );
}

const topText = () => document.querySelector('p[aria-live]')?.textContent;

describe('SettingsResults', () => {
  it('mostra a contagem no topo com o termo e o número de categorias', () => {
    show('rodadas');
    expect(topText()).toBe('3 configurações com “rodadas” em 1 categoria. Os campos já podem ser editados aqui.');
  });

  it('usa o singular com uma configuração em uma categoria', () => {
    show('decomposicao');
    expect(topText()).toBe('1 configuração com “decomposicao” em 1 categoria. Os campos já podem ser editados aqui.');
  });

  it('cada grupo tem o título, Abrir a categoria e as essenciais antes do Avançado › subgrupo', () => {
    show('rodadas');
    expect(screen.getByRole('heading', { level: 2, name: 'Revisões' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Abrir a categoria' })).toBeTruthy();
    const order = [...document.querySelectorAll('[data-testid="campo"], h3')].map((item) => item.textContent);
    expect(order).toEqual(['main.review_rounds.spec', 'main.review_rounds.plan', 'Avançado › Rodadas das etapas do projeto', 'main.project_rounds.decompose']);
  });

  it('marca os trechos achados no nome, na chave, na descrição, na categoria e no subgrupo', () => {
    const first = show('rodadas');
    const spec = document.getElementById('main.review_rounds.spec') as HTMLElement;
    expect([...spec.querySelectorAll('mark')].map((item) => item.textContent)).toEqual(['Rodadas', 'Rodadas']);
    first.unmount();
    show('revisoes');
    expect(screen.getByRole('heading', { level: 2 }).querySelector('mark')?.textContent).toBe('Revisões');
    expect(document.getElementById('main.review_rounds.spec')?.querySelector('code mark')).toBeNull();
    cleanup();
    show('etapas');
    expect(document.querySelector('h3 mark')?.textContent).toBe('etapas');
  });

  it('Abrir a categoria chama onOpen com a categoria e a primeira chave só quando ela é avançada', async () => {
    const onOpen = vi.fn();
    show('portao', { onOpen });
    await userEvent.click(screen.getByRole('button', { name: 'Abrir a categoria' }));
    expect(onOpen).toHaveBeenCalledWith('Condução', 'loops.limits.portao-repetido');
    cleanup();
    const second = vi.fn();
    show('rodadas', { onOpen: second });
    await userEvent.click(screen.getByRole('button', { name: 'Abrir a categoria' }));
    expect(second).toHaveBeenCalledWith('Revisões', null);
  });

  it('sem resultado mostra Nenhuma configuração, o que a busca olha e Limpar a busca', () => {
    show('fuso horario');
    expect(screen.getByText('Nenhuma configuração com “fuso horario”')).toBeTruthy();
    expect(screen.getByText('A busca olha o nome, a chave (como main.panel_port) e a descrição de todas as configurações, inclusive as do Avançado.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Limpar a busca' })).toBeTruthy();
  });

  it('Limpar a busca chama onClear', async () => {
    const onClear = vi.fn();
    show('fuso horario', { onClear });
    await userEvent.click(screen.getByRole('button', { name: 'Limpar a busca' }));
    expect(onClear).toHaveBeenCalledTimes(1);
  });
});
