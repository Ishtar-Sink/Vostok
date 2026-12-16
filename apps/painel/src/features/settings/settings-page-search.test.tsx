import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { stubMatchMedia } from './match-media-stub';
import { SETTINGS_FIXTURE } from './settings-fixture';
import { SettingsPage } from './settings-page';

function mockRead(body: unknown) {
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response(JSON.stringify(body), { status: 200 }))));
}

async function ready() {
  await screen.findByRole('heading', { name: 'Painel e projeto' });
}

const nav = () => screen.getByRole('navigation', { name: 'Categorias' });
const search = () => screen.getByRole('searchbox', { name: 'Buscar configuração' }) as HTMLInputElement;
const type = async (text: string) => userEvent.type(search(), text);
const topText = () => document.querySelector('p[aria-live]')?.textContent;
const headings = (level: number) => screen.getAllByRole('heading', { level }).map((item) => item.textContent);

beforeEach(() => {
  stubMatchMedia(false);
  Element.prototype.scrollIntoView = vi.fn();
  window.scrollTo = vi.fn() as typeof window.scrollTo;
  window.location.hash = '';
  mockRead(SETTINGS_FIXTURE);
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe('busca na tela de Configurações', () => {
  it('digitar troca o painel da categoria pelos resultados com a contagem no topo', async () => {
    render(<SettingsPage />);
    await ready();
    await type('rodadas');
    expect(screen.queryByRole('heading', { level: 2, name: 'Painel e projeto' })).toBeNull();
    expect(topText()).toBe('3 configurações com “rodadas” em 1 categoria. Os campos já podem ser editados aqui.');
  });

  it('horario acha horário', async () => {
    render(<SettingsPage />);
    await ready();
    await type('horario');
    const row = document.getElementById('documents.cutoff_hour') as HTMLElement;
    expect(within(row).getByText('Horário', { selector: 'mark' })).toBeTruthy();
  });

  it('porta mostra Painel e projeto antes de Condução › Avançado › Voltas', async () => {
    render(<SettingsPage />);
    await ready();
    await type('porta');
    expect(headings(2)).toEqual(['Painel e projeto', 'Condução']);
    expect(headings(3)).toContain('Avançado › Voltas');
  });

  it('revisao rodadas exige as duas palavras', async () => {
    render(<SettingsPage />);
    await ready();
    await type('revisao rodadas');
    expect(document.getElementById('main.review_rounds.spec')).not.toBeNull();
    expect(document.getElementById('main.review_rounds.plan')).not.toBeNull();
    expect(document.getElementById('main.project_rounds.decompose')).toBeNull();
    await userEvent.clear(search());
    await type('revisao fuso');
    expect(screen.getByText(/Nenhuma configuração com/)).toBeTruthy();
  });

  it('editar um resultado entra na barra e no ponto da categoria', async () => {
    render(<SettingsPage />);
    await ready();
    await type('rodadas');
    fireEvent.input(screen.getByLabelText('Rodadas da revisão da spec'), { target: { value: '2' } });
    expect(screen.getByRole('status').textContent).toContain('1 mudança em Revisões');
    const item = within(nav()).getByRole('button', { name: /Revisões/ });
    expect(within(item).getByRole('img', { name: 'Com mudanças não salvas' })).toBeTruthy();
  });

  it('a mudança feita no resultado continua depois de limpar a busca', async () => {
    render(<SettingsPage />);
    await ready();
    await type('rodadas');
    fireEvent.input(screen.getByLabelText('Rodadas da revisão da spec'), { target: { value: '2' } });
    await userEvent.clear(search());
    fireEvent.click(within(nav()).getByRole('button', { name: /Revisões/ }));
    expect((screen.getByLabelText('Rodadas da revisão da spec') as HTMLInputElement).value).toBe('2');
  });

  it('Abrir a categoria de uma avançada abre o Avançado, destaca a chave e limpa a busca', async () => {
    render(<SettingsPage />);
    await ready();
    await type('portao');
    fireEvent.click(screen.getByRole('button', { name: 'Abrir a categoria' }));
    expect(search().value).toBe('');
    const target = document.getElementById('loops.limits.portao-repetido') as HTMLElement;
    expect(within(nav()).getByRole('button', { name: /Condução/ }).getAttribute('aria-current')).toBe('page');
    expect(screen.getByRole('button', { name: /Avançado/ }).getAttribute('aria-expanded')).toBe('true');
    expect(target.getAttribute('data-destaque')).toBe('true');
    expect(Element.prototype.scrollIntoView).toHaveBeenCalled();
  });

  it('Abrir a categoria com uma essencial abre a categoria no topo sem destaque', async () => {
    render(<SettingsPage />);
    await ready();
    await type('rodadas');
    fireEvent.click(screen.getByRole('button', { name: 'Abrir a categoria' }));
    expect(window.scrollTo).toHaveBeenCalledWith(0, 0);
    expect(document.querySelector('[data-destaque]')).toBeNull();
    expect(screen.getByRole('heading', { level: 2, name: 'Revisões' })).toBeTruthy();
  });

  it('Esc limpa a busca e volta à categoria', async () => {
    render(<SettingsPage />);
    await ready();
    await type('rodadas');
    await userEvent.keyboard('{Escape}');
    expect(search().value).toBe('');
    expect(screen.getByRole('heading', { level: 2, name: 'Painel e projeto' })).toBeTruthy();
  });

  it('fuso horario mostra o estado vazio e Limpar a busca volta à categoria', async () => {
    render(<SettingsPage />);
    await ready();
    await type('fuso horario');
    expect(screen.getByText('Nenhuma configuração com “fuso horario”')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Limpar a busca' }));
    expect(screen.getByRole('heading', { level: 2, name: 'Painel e projeto' })).toBeTruthy();
  });

  it('a lista de categorias mostra a contagem e esmaece as sem resultado', async () => {
    render(<SettingsPage />);
    await ready();
    await type('rodadas');
    expect(within(nav()).getByRole('button', { name: /Revisões/ }).textContent).toContain('3');
    expect(within(nav()).getByRole('button', { name: /Execução/ }).getAttribute('data-empty')).toBe('true');
  });

  it('clicar numa categoria com resultado rola até o grupo dela', async () => {
    render(<SettingsPage />);
    await ready();
    await type('rodadas');
    fireEvent.click(within(nav()).getByRole('button', { name: /Revisões/ }));
    const scroll = vi.mocked(Element.prototype.scrollIntoView);
    expect(scroll.mock.contexts.some((target) => (target as HTMLElement).id === 'resultado-revisoes')).toBe(true);
  });

  it('a tecla / leva o foco à busca em qualquer ponto da tela', async () => {
    render(<SettingsPage />);
    await ready();
    await userEvent.keyboard('/');
    expect(document.activeElement).toBe(search());
  });
});
