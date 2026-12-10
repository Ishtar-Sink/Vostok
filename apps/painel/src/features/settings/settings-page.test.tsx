import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { saveAllSettings } from '../../shared/api';
import { navigate } from '../../shared/router';
import { SETTINGS_FIXTURE } from './settings-fixture';
import { SettingsPage } from './settings-page';

vi.mock('../../shared/api', async (original) => ({
  ...(await original<typeof import('../../shared/api')>()),
  saveAllSettings: vi.fn(),
}));
vi.mock('../../shared/router', async (original) => ({
  ...(await original<typeof import('../../shared/router')>()),
  navigate: vi.fn(),
}));

const save = vi.mocked(saveAllSettings);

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

async function ready() {
  await screen.findByRole('heading', { name: 'Autonomia' });
}

const button = (name: string) => screen.getByRole('button', { name }) as HTMLButtonElement;
const nav = () => screen.getByRole('navigation', { name: 'Grupos de configuração' });
const openGroup = (name: string) => fireEvent.click(within(nav()).getByRole('button', { name: new RegExp(name) }));
const field = (label: string) => screen.getByLabelText(label) as HTMLInputElement;

beforeEach(() => {
  save.mockReset();
  vi.mocked(navigate).mockReset();
  window.location.hash = '';
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('SettingsPage', () => {
  it('mostra o carregando e depois todas as configurações do catálogo', async () => {
    mockRead(SETTINGS_FIXTURE);
    render(<SettingsPage />);
    expect(screen.getByText('Carregando as configurações')).toBeTruthy();
    await ready();
    const names = ['Autonomia', 'Revisões', 'Tarefas', 'Documentos', 'Tema', 'Specs', 'Modelos', 'Memória'];
    expect(within(nav()).getAllByRole('button').map((item) => item.textContent?.replace(/\d+$/, ''))).toEqual(names);
    for (const name of names) {
      openGroup(name);
      expect(screen.getByRole('heading', { name })).toBeTruthy();
      for (const key of SETTINGS_FIXTURE.chaves.filter((item) => item.grupo === name)) {
        expect(document.getElementById(key.chave)).not.toBeNull();
        expect(screen.getAllByText(key.rotulo).length).toBeGreaterThan(0);
      }
    }
    openGroup('Tarefas');
    expect(field('extra_do_usuario').tagName).toBe('TEXTAREA');
    expect(field('extra_do_usuario').value).toBe('a: 1');
  });

  it('o cabeçalho tem o título e a frase', async () => {
    mockRead(SETTINGS_FIXTURE);
    render(<SettingsPage />);
    await ready();
    expect(screen.getByRole('heading', { level: 1, name: 'Configurações' })).toBeTruthy();
    expect(screen.getByText('Todas as configurações do harness deste projeto. Os valores ficam em vostok/config.')).toBeTruthy();
    expect(screen.queryByText('Projeto')).toBeNull();
  });

  it('mostra o erro da leitura com Tentar de novo', async () => {
    const fake = vi.fn(() => Promise.resolve(new Response('{}', { status: 500 })));
    vi.stubGlobal('fetch', fake);
    render(<SettingsPage />);
    await screen.findByText('Não foi possível ler as configurações');
    fireEvent.click(button('Tentar de novo'));
    await waitFor(() => expect(fake).toHaveBeenCalledTimes(2));
  });

  it('grava só as chaves mudadas com o sha256 dos arquivos delas', async () => {
    mockRead(SETTINGS_FIXTURE);
    save.mockResolvedValue({ ok: true, data: SETTINGS_FIXTURE });
    render(<SettingsPage />);
    await ready();
    fireEvent.input(field('Limite de decisões'), { target: { value: '5' } });
    openGroup('Memória');
    fireEvent.input(field('Máximo de resultados da busca'), { target: { value: '9' } });
    expect(screen.getByText('Há 2 mudanças não salvas.')).toBeTruthy();
    fireEvent.click(button('Salvar'));
    await waitFor(() => expect(save).toHaveBeenCalledTimes(1));
    expect(save).toHaveBeenCalledWith(
      { 'autonomy.yml': SETTINGS_FIXTURE.arquivos['autonomy.yml'], 'memory.yml': SETTINGS_FIXTURE.arquivos['memory.yml'] },
      { 'autonomy.max_decisions': 5, 'memory.search_max_results': 9 },
    );
    expect((await screen.findByRole('status')).tagName).toBe('ASIDE');
    expect((await screen.findByRole('status')).textContent).toBe('Configurações salvas.');
    expect(screen.getByText('Nenhuma mudança.')).toBeTruthy();
  });

  it('chave estrutural pede confirmação com o aviso antes de gravar', async () => {
    mockRead(SETTINGS_FIXTURE);
    save.mockResolvedValue({ ok: true, data: SETTINGS_FIXTURE });
    render(<SettingsPage />);
    await ready();
    openGroup('Tarefas');
    fireEvent.input(field('Subseção de mudanças'), { target: { value: 'Alterar' } });
    fireEvent.click(button('Salvar'));
    const dialog = await screen.findByRole('dialog', { name: 'Confirmar mudança estrutural' });
    expect(dialog.textContent).toContain('Mudar isto quebra as tarefas existentes.');
    expect(save).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Continuar editando' }));
    expect(screen.queryByRole('dialog', { name: 'Confirmar mudança estrutural' })).toBeNull();
    expect(save).not.toHaveBeenCalled();
    expect(field('Subseção de mudanças').value).toBe('Alterar');
    fireEvent.click(button('Salvar'));
    const again = await screen.findByRole('dialog', { name: 'Confirmar mudança estrutural' });
    fireEvent.click(within(again).getByRole('button', { name: 'Salvar mesmo assim' }));
    await waitFor(() => expect(save).toHaveBeenCalledTimes(1));
    expect(save).toHaveBeenCalledWith({ 'tasks.yml': SETTINGS_FIXTURE.arquivos['tasks.yml'] }, { 'tasks.change_subsection': 'Alterar' });
  });

  it('chave de skill mostra o pedido ao chat', async () => {
    mockRead(SETTINGS_FIXTURE);
    render(<SettingsPage />);
    await ready();
    openGroup('Tema');
    const brand = document.getElementById('documents.brand.name') as HTMLElement;
    expect(within(brand).getByLabelText('Nome da marca')).toBeTruthy();
    expect(within(brand).getByText('customize a marca dos documentos')).toBeTruthy();
    expect(within(brand).getByRole('button', { name: 'Copiar o pedido' })).toBeTruthy();
  });

  it('o grupo Tema tem as cores, as fontes e a marca, e Documentos não', async () => {
    mockRead(SETTINGS_FIXTURE);
    render(<SettingsPage />);
    await ready();
    const theme = ['Nome da marca', 'Cor principal da marca', 'Fonte dos títulos'];
    openGroup('Tema');
    for (const label of theme) expect(screen.getAllByText(label).length).toBeGreaterThan(0);
    openGroup('Documentos');
    expect(screen.getAllByText('Tamanho máximo para embutir').length).toBeGreaterThan(0);
    for (const label of theme) expect(screen.queryByText(label)).toBeNull();
  });

  it('mostra os erros por chave do 422 no grupo da chave', async () => {
    mockRead(SETTINGS_FIXTURE);
    save.mockResolvedValue({ ok: false, status: 422, erros: { 'autonomy.max_decisions': 'o valor deve ser um número inteiro de 0 em diante' } });
    render(<SettingsPage />);
    await ready();
    fireEvent.input(field('Limite de decisões'), { target: { value: '3' } });
    openGroup('Tarefas');
    fireEvent.click(button('Salvar'));
    await screen.findByRole('heading', { name: 'Autonomia' });
    expect(await screen.findByText('o valor deve ser um número inteiro de 0 em diante')).toBeTruthy();
    expect(field('Limite de decisões').getAttribute('aria-invalid')).toBe('true');
    expect(field('Limite de decisões').value).toBe('3');
  });

  it('mostra o conflito do 409 com Recarregar', async () => {
    const fake = mockRead(SETTINGS_FIXTURE);
    save.mockResolvedValue({ ok: false, status: 409, arquivo: 'autonomy.yml' });
    render(<SettingsPage />);
    await ready();
    fireEvent.input(field('Limite de decisões'), { target: { value: '3' } });
    fireEvent.click(button('Salvar'));
    const alert = await screen.findByRole('alert');
    expect(alert.tagName).toBe('ASIDE');
    expect(alert.textContent).toContain('O arquivo autonomy.yml mudou fora do painel.');
    fireEvent.click(within(alert).getByRole('button', { name: 'Recarregar' }));
    await waitFor(() => expect(fake).toHaveBeenCalledTimes(2));
  });

  it('recusa número inválido sem chamar a gravação', async () => {
    mockRead(SETTINGS_FIXTURE);
    render(<SettingsPage />);
    await ready();
    fireEvent.input(field('Limite de decisões'), { target: { value: '' } });
    fireEvent.click(button('Salvar'));
    expect(await screen.findByText('Informe um número inteiro.')).toBeTruthy();
    expect(save).not.toHaveBeenCalled();
  });

  it('descartar volta aos valores lidos', async () => {
    mockRead(SETTINGS_FIXTURE);
    render(<SettingsPage />);
    await ready();
    expect(button('Salvar').disabled).toBe(true);
    fireEvent.input(field('Limite de decisões'), { target: { value: '8' } });
    expect(screen.getByText('Há 1 mudança não salva.')).toBeTruthy();
    fireEvent.click(button('Descartar'));
    expect(field('Limite de decisões').value).toBe('0');
    expect(screen.getByText('Nenhuma mudança.')).toBeTruthy();
    expect(button('Salvar').disabled).toBe(true);
  });

  it('a âncora da chave leva ao campo e o destaca', async () => {
    const scroll = vi.fn();
    Element.prototype.scrollIntoView = scroll;
    window.location.hash = '#tasks.change_subsection';
    mockRead(SETTINGS_FIXTURE);
    render(<SettingsPage />);
    await screen.findByRole('heading', { name: 'Tarefas' });
    const target = document.getElementById('tasks.change_subsection') as HTMLElement;
    expect(target.getAttribute('data-destaque')).toBe('true');
    await waitFor(() => expect(scroll.mock.contexts).toContain(target));
  });

  it('a âncora do grupo leva ao grupo', async () => {
    const scroll = vi.fn();
    Element.prototype.scrollIntoView = scroll;
    window.location.hash = '#documents';
    mockRead(SETTINGS_FIXTURE);
    render(<SettingsPage />);
    await screen.findByRole('heading', { name: 'Documentos' });
    const section = document.getElementById('documents') as HTMLElement;
    expect(section.tagName).toBe('SECTION');
    await waitFor(() => expect(scroll.mock.contexts).toContain(section));
  });

  it('a âncora do Tema abre o grupo Tema', async () => {
    const scroll = vi.fn();
    Element.prototype.scrollIntoView = scroll;
    window.location.hash = '#tema';
    mockRead(SETTINGS_FIXTURE);
    render(<SettingsPage />);
    await screen.findByRole('heading', { name: 'Tema' });
    const section = document.getElementById('tema') as HTMLElement;
    expect(section.tagName).toBe('SECTION');
    await waitFor(() => expect(scroll.mock.contexts).toContain(section));
  });

  it('a âncora de uma chave do Tema abre o Tema', async () => {
    Element.prototype.scrollIntoView = vi.fn();
    window.location.hash = '#documents.brand.primary';
    mockRead(SETTINGS_FIXTURE);
    render(<SettingsPage />);
    await screen.findByRole('heading', { name: 'Tema' });
    const target = document.getElementById('documents.brand.primary') as HTMLElement;
    expect(target.getAttribute('data-destaque')).toBe('true');
  });

  it('pede confirmação ao sair com mudança pendente e fica ao cancelar', async () => {
    mockRead(SETTINGS_FIXTURE);
    const followed = vi.fn((event: { preventDefault: () => void }) => event.preventDefault());
    render(
      <>
        <a href="/tarefas" onClick={followed}>Tarefas</a>
        <SettingsPage />
      </>,
    );
    await ready();
    fireEvent.input(field('Limite de decisões'), { target: { value: '4' } });
    fireEvent.click(screen.getByRole('link', { name: 'Tarefas' }));
    const dialog = await screen.findByRole('dialog', { name: 'Sair sem salvar?' });
    await waitFor(() => expect(document.activeElement).toBe(within(dialog).getByRole('button', { name: 'Continuar editando' })));
    expect(followed).not.toHaveBeenCalled();
    expect(navigate).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Continuar editando' }));
    expect(screen.queryByRole('dialog', { name: 'Sair sem salvar?' })).toBeNull();
    fireEvent.click(screen.getByRole('link', { name: 'Tarefas' }));
    fireEvent.click(within(await screen.findByRole('dialog', { name: 'Sair sem salvar?' })).getByRole('button', { name: 'Sair sem salvar' }));
    expect(navigate).toHaveBeenCalledWith('/tarefas');
  });

  it('sai sem confirmação quando não há mudança', async () => {
    mockRead(SETTINGS_FIXTURE);
    const followed = vi.fn((event: { preventDefault: () => void }) => event.preventDefault());
    render(
      <>
        <a href="/tarefas" onClick={followed}>Tarefas</a>
        <SettingsPage />
      </>,
    );
    await ready();
    fireEvent.click(screen.getByRole('link', { name: 'Tarefas' }));
    expect(followed).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('pede a confirmação do navegador ao fechar com mudança pendente', async () => {
    mockRead(SETTINGS_FIXTURE);
    render(<SettingsPage />);
    await ready();
    const before = new Event('beforeunload', { cancelable: true });
    window.dispatchEvent(before);
    expect(before.defaultPrevented).toBe(false);
    fireEvent.input(field('Limite de decisões'), { target: { value: '4' } });
    const after = new Event('beforeunload', { cancelable: true });
    window.dispatchEvent(after);
    expect(after.defaultPrevented).toBe(true);
  });
});
