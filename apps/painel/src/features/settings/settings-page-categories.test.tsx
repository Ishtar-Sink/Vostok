import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { saveAllSettings } from '../../shared/api';
import { navigate } from '../../shared/router';
import { SETTINGS_FIXTURE } from './settings-fixture';
import { SettingsPage } from './settings-page';
import { stubMatchMedia } from './match-media-stub';

vi.mock('../../shared/api', async (original) => ({
  ...(await original<typeof import('../../shared/api')>()),
  saveAllSettings: vi.fn(),
}));
vi.mock('../../shared/router', async (original) => ({
  ...(await original<typeof import('../../shared/router')>()),
  navigate: vi.fn(),
}));

const save = vi.mocked(saveAllSettings);
const WARNING = 'Mudar isto quebra as tarefas existentes.';

function mockRead(...bodies: unknown[]) {
  let call = 0;
  const fake = vi.fn(() => {
    const body = bodies[Math.min(call, bodies.length - 1)];
    call += 1;
    return Promise.resolve(new Response(JSON.stringify(body), { status: 200 }));
  });
  vi.stubGlobal('fetch', fake);
  return fake;
}

const nav = () => screen.getByRole('navigation', { name: 'Categorias' });
const categoryButton = (name: string) => within(nav()).getByRole('button', { name: new RegExp(name) });
const advancedToggle = () => screen.getByRole('button', { name: /Avançado/ });
const field = (label: string) => screen.getByLabelText(label) as HTMLInputElement;
const barText = () => document.querySelector('[data-state] [role="status"]')?.textContent;

async function open(name: string) {
  mockRead(SETTINGS_FIXTURE);
  render(<SettingsPage />);
  await screen.findByRole('heading', { level: 2, name });
}

beforeAll(() => {
  Element.prototype.scrollIntoView = vi.fn();
});

beforeEach(() => {
  stubMatchMedia(false);
  save.mockReset();
  vi.mocked(navigate).mockReset();
  window.location.hash = '';
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('SettingsPage: categorias, Avançado e endereços', () => {
  it('abre em Painel e projeto com a porta na primeira linha e a nota do endereço atual', async () => {
    await open('Painel e projeto');
    const panel = screen.getByRole('heading', { level: 2, name: 'Painel e projeto' }).closest('section') as HTMLElement;
    const first = panel.querySelector('[data-column="label"]') as HTMLElement;
    expect(first.querySelector('p')?.textContent).toBe('Porta do painel');
    const note = `Vale na próxima vez que o painel abrir. Agora ele está em 127.0.0.1:${window.location.port}.`;
    expect(screen.getAllByText(note)).toHaveLength(1);
    expect((document.getElementById('main.panel_port') as HTMLElement).textContent).toContain(note);
    expect(categoryButton('Painel e projeto').getAttribute('aria-current')).toBe('page');
  });

  it('o Avançado abre e fecha, e a lista continua depois do conteúdo', async () => {
    await open('Painel e projeto');
    expect(advancedToggle().getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByLabelText('Próxima spec')).toBeNull();
    fireEvent.click(advancedToggle());
    expect(advancedToggle().getAttribute('aria-expanded')).toBe('true');
    expect(screen.getByLabelText('Próxima spec')).toBeTruthy();
    fireEvent.click(advancedToggle());
    expect(advancedToggle().getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByLabelText('Próxima spec')).toBeNull();
    const panel = screen.getByRole('heading', { level: 2, name: 'Painel e projeto' }).closest('section') as HTMLElement;
    expect(panel.compareDocumentPosition(nav()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('o Avançado aberto vale por categoria até sair da tela', async () => {
    await open('Painel e projeto');
    fireEvent.click(advancedToggle());
    fireEvent.click(categoryButton('Condução'));
    await screen.findByRole('heading', { level: 2, name: 'Condução' });
    expect(advancedToggle().getAttribute('aria-expanded')).toBe('false');
    fireEvent.click(categoryButton('Painel e projeto'));
    await screen.findByRole('heading', { level: 2, name: 'Painel e projeto' });
    expect(advancedToggle().getAttribute('aria-expanded')).toBe('true');
    cleanup();
    await open('Painel e projeto');
    expect(advancedToggle().getAttribute('aria-expanded')).toBe('false');
  });

  it('uma mudança com o Avançado fechado aparece na barra e no ponto da categoria', async () => {
    await open('Painel e projeto');
    fireEvent.click(advancedToggle());
    fireEvent.input(field('Próxima spec'), { target: { value: '120' } });
    fireEvent.click(advancedToggle());
    expect(barText()).toBe('1 mudança em Painel e projeto');
    expect(within(categoryButton('Painel e projeto')).getByRole('img', { name: 'Com mudanças não salvas' })).toBeTruthy();
  });

  it('a lista mostra o ponto vermelho da categoria com erro', async () => {
    await open('Painel e projeto');
    fireEvent.click(categoryButton('Condução'));
    await screen.findByRole('heading', { level: 2, name: 'Condução' });
    fireEvent.input(field('Limite de decisões'), { target: { value: '' } });
    fireEvent.click(screen.getByRole('button', { name: 'Salvar' }));
    await screen.findByRole('heading', { level: 2, name: 'Condução' });
    expect(within(categoryButton('Condução')).getByRole('img', { name: 'Com erro' })).toBeTruthy();
    expect(save).not.toHaveBeenCalled();
  });

  it('#main.panel_port abre Painel e projeto', async () => {
    window.location.hash = '#main.panel_port';
    await open('Painel e projeto');
    await waitFor(() => expect((document.getElementById('main.panel_port') as HTMLElement).getAttribute('data-destaque')).toBe('true'));
  });

  it('a âncora de uma chave avançada abre a categoria com o Avançado aberto', async () => {
    window.location.hash = '#loops.limits.portao-repetido';
    await open('Condução');
    expect(advancedToggle().getAttribute('aria-expanded')).toBe('true');
    expect((document.getElementById('loops.limits.portao-repetido') as HTMLElement).getAttribute('data-destaque')).toBe('true');
  });

  it('trocar de categoria pela lista volta ao topo da tela', async () => {
    const toTop = vi.spyOn(window, 'scrollTo').mockImplementation(() => {});
    await open('Painel e projeto');
    fireEvent.click(categoryButton('Condução'));
    await screen.findByRole('heading', { level: 2, name: 'Condução' });
    expect(toTop).toHaveBeenCalledWith(0, 0);
  });

  it('#conducao abre Condução', async () => {
    window.location.hash = '#conducao';
    await open('Condução');
    expect(categoryButton('Condução').getAttribute('aria-current')).toBe('page');
  });

  it('#autonomy abre a categoria padrão do arquivo', async () => {
    window.location.hash = '#autonomy';
    await open('Condução');
    expect(document.getElementById('autonomy.max_decisions')).not.toBeNull();
  });

  it('#nada abre Painel e projeto sem erro', async () => {
    window.location.hash = '#nada';
    await open('Painel e projeto');
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('o selo Estrutural aparece sempre e o aviso completo só depois da mudança, com "· 1 estrutural" na barra', async () => {
    window.location.hash = '#formato';
    await open('Pastas e formato');
    fireEvent.click(advancedToggle());
    expect(screen.getByText('Estrutural')).toBeTruthy();
    expect(screen.queryByText(WARNING)).toBeNull();
    fireEvent.input(field('Subseção de mudanças'), { target: { value: 'Alterar' } });
    expect(screen.getAllByText(WARNING)).toHaveLength(1);
    const marker = screen.getByText('· 1 estrutural');
    expect(marker.tagName).toBe('SPAN');
    expect(barText()).toBe('1 mudança em Pastas e formato · 1 estrutural');
  });

  it('Desfazer tira a mudança, o ponto e a contagem', async () => {
    await open('Painel e projeto');
    fireEvent.click(categoryButton('Condução'));
    await screen.findByRole('heading', { level: 2, name: 'Condução' });
    fireEvent.input(field('Limite de decisões'), { target: { value: '5' } });
    expect(barText()).toBe('1 mudança em Condução');
    expect(within(categoryButton('Condução')).getByRole('img', { name: 'Com mudanças não salvas' })).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Desfazer' }));
    await waitFor(() => expect(field('Limite de decisões').value).toBe('0'));
    expect(barText()).toBe('Nenhuma mudança.');
    expect(within(categoryButton('Condução')).queryByRole('img')).toBeNull();
  });
});
