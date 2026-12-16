import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { saveAllSettings } from '../../shared/api';
import { stubMatchMedia } from './match-media-stub';
import { SETTINGS_FIXTURE } from './settings-fixture';
import { SettingsPage } from './settings-page';

vi.mock('../../shared/api', async (original) => ({
  ...(await original<typeof import('../../shared/api')>()),
  saveAllSettings: vi.fn(),
}));

const save = vi.mocked(saveAllSettings);

function mockRead() {
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response(JSON.stringify(SETTINGS_FIXTURE), { status: 200 }))));
}

async function ready() {
  await screen.findByRole('heading', { name: 'Painel e projeto' });
}

const nav = () => screen.getByRole('navigation', { name: 'Categorias' });
const openGroup = (name: RegExp) => fireEvent.click(within(nav()).getByRole('button', { name }));
const field = (label: string) => screen.getByLabelText(label) as HTMLInputElement;
const button = (name: string) => screen.getByRole('button', { name }) as HTMLButtonElement;
const barText = () => document.querySelector('[data-state] [role="status"], [data-state] [role="alert"]')?.textContent;

async function emptyPort() {
  fireEvent.input(field('Porta do painel'), { target: { value: '' } });
  fireEvent.click(button('Salvar'));
}

beforeEach(() => {
  save.mockReset();
  stubMatchMedia(false);
  Element.prototype.scrollIntoView = vi.fn();
  window.scrollTo = vi.fn() as typeof window.scrollTo;
  window.location.hash = '';
  mockRead();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('barra de salvar na tela de Configurações', () => {
  it('a barra aparece sempre, com Nenhuma mudança e os botões desligados', async () => {
    render(<SettingsPage />);
    await ready();
    const status = screen.getByRole('status');
    expect(status.textContent).toBe('Nenhuma mudança.');
    expect(nav().compareDocumentPosition(status) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(button('Descartar').disabled).toBe(true);
    expect(button('Salvar').disabled).toBe(true);
  });

  it('mudar um campo liga os botões e conta a mudança e a categoria', async () => {
    render(<SettingsPage />);
    await ready();
    fireEvent.input(field('Porta do painel'), { target: { value: '5000' } });
    expect(barText()).toBe('1 mudança em Painel e projeto');
    expect(button('Descartar').disabled).toBe(false);
    expect(button('Salvar').disabled).toBe(false);
  });

  it('erro numa chave do Avançado fechado de outra categoria: ponto vermelho, Salvar desligado e Ir ao campo abre a categoria e o Avançado', async () => {
    render(<SettingsPage />);
    await ready();
    fireEvent.click(screen.getByRole('button', { name: /Avançado/ }));
    fireEvent.input(field('Próxima spec'), { target: { value: '' } });
    openGroup(/Condução/);
    fireEvent.click(button('Salvar'));
    expect(barText()).toBe('1 campo com erro. Corrija para salvar.Ir ao campo');
    expect(button('Salvar').disabled).toBe(true);
    expect(within(nav()).getByRole('img', { name: 'Com erro' })).toBeTruthy();
    expect(screen.getByRole('heading', { level: 2, name: 'Condução' })).toBeTruthy();
    fireEvent.click(button('Ir ao campo'));
    expect(screen.getByRole('heading', { level: 2, name: 'Painel e projeto' })).toBeTruthy();
    expect(screen.getByRole('button', { name: /Avançado/ }).getAttribute('aria-expanded')).toBe('true');
    expect(document.getElementById('sequences.specs')?.getAttribute('data-destaque')).toBe('true');
  });

  it('Ir ao campo foca o campo com erro', async () => {
    render(<SettingsPage />);
    await ready();
    await emptyPort();
    fireEvent.click(button('Ir ao campo'));
    const input = document.getElementById('main.panel_port')?.querySelector('input');
    expect(document.activeElement).toBe(input);
  });

  it('Ir ao campo com a busca ativa e o campo fora dos resultados limpa a busca', async () => {
    render(<SettingsPage />);
    await ready();
    await emptyPort();
    await userEvent.type(screen.getByRole('searchbox', { name: 'Buscar configuração' }), 'rodadas');
    fireEvent.click(button('Ir ao campo'));
    expect((screen.getByRole('searchbox') as HTMLInputElement).value).toBe('');
    expect(document.getElementById('main.panel_port')).not.toBeNull();
  });

  it('Salvar com sucesso mostra Salvo em vostok/config e some depois de alguns segundos', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    save.mockResolvedValue({ ok: true, data: SETTINGS_FIXTURE });
    render(<SettingsPage />);
    await ready();
    fireEvent.input(field('Porta do painel'), { target: { value: '5000' } });
    fireEvent.click(button('Salvar'));
    await waitFor(() => expect(barText()).toBe('Salvo em vostok/config/main.yml.'));
    await act(async () => {});
    await act(async () => {
      vi.advanceTimersByTime(6000);
    });
    expect(barText()).toBe('Nenhuma mudança.');
  });

  it('salvando mostra Salvando 1 mudança… com os botões desligados', async () => {
    save.mockReturnValue(new Promise(() => {}));
    render(<SettingsPage />);
    await ready();
    fireEvent.input(field('Porta do painel'), { target: { value: '5000' } });
    fireEvent.click(button('Salvar'));
    await waitFor(() => expect(barText()).toBe('Salvando 1 mudança…'));
    expect(button('Descartar').disabled).toBe(true);
    expect(button('Salvando…').disabled).toBe(true);
  });

  it('409 mostra a mensagem com Recarregar e os botões ligados', async () => {
    save.mockResolvedValue({ ok: false, status: 409, arquivo: 'main.yml' });
    render(<SettingsPage />);
    await ready();
    fireEvent.input(field('Porta do painel'), { target: { value: '5000' } });
    fireEvent.click(button('Salvar'));
    await waitFor(() => expect(barText()).toContain('O arquivo main.yml mudou fora do painel.'));
    expect(button('Recarregar')).toBeTruthy();
    expect(button('Descartar').disabled).toBe(false);
    expect(button('Salvar').disabled).toBe(false);
  });

  it('422 põe o erro em cada campo, a mensagem no lugar do texto e os botões ligados', async () => {
    save.mockResolvedValue({ ok: false, status: 422, erros: { 'main.panel_port': 'Porta ocupada.', 'main.harness.repository': 'Repositório inválido.' } });
    render(<SettingsPage />);
    await ready();
    fireEvent.input(field('Porta do painel'), { target: { value: '5000' } });
    fireEvent.click(button('Salvar'));
    await waitFor(() => expect(barText()).toContain('O servidor recusou 2 campos. Corrija e salve de novo.'));
    expect(screen.getByText('Porta ocupada.')).toBeTruthy();
    expect(button('Salvar').disabled).toBe(false);
  });

  it('403 mostra a mensagem do servidor com os botões ligados', async () => {
    save.mockResolvedValue({ ok: false, status: 403, message: 'Sessão inválida.' });
    render(<SettingsPage />);
    await ready();
    fireEvent.input(field('Porta do painel'), { target: { value: '5000' } });
    fireEvent.click(button('Salvar'));
    await waitFor(() => expect(barText()).toBe('Sessão inválida.'));
    expect(button('Descartar').disabled).toBe(false);
    expect(button('Salvar').disabled).toBe(false);
  });

  it('um erro local depois de uma recusa troca a recusa pelo erro', async () => {
    save.mockResolvedValue({ ok: false, status: 409, arquivo: 'main.yml' });
    render(<SettingsPage />);
    await ready();
    fireEvent.input(field('Porta do painel'), { target: { value: '5000' } });
    fireEvent.click(button('Salvar'));
    await waitFor(() => expect(barText()).toContain('mudou fora do painel'));
    fireEvent.input(field('Porta do painel'), { target: { value: '' } });
    fireEvent.click(button('Salvar'));
    expect(barText()).toContain('1 campo com erro.');
    expect(barText()).not.toContain('mudou fora do painel');
  });

  it('a chave estrutural mostra a contagem de estrutural na barra com Salvar primário', async () => {
    render(<SettingsPage />);
    await ready();
    openGroup(/Pastas e formato/);
    fireEvent.click(screen.getByRole('button', { name: /Avançado/ }));
    fireEvent.input(field('Subseção de mudanças'), { target: { value: 'Alterar' } });
    expect(barText()).toBe('1 mudança em Pastas e formato · 1 estrutural');
    expect(button('Salvar').disabled).toBe(false);
  });
});
