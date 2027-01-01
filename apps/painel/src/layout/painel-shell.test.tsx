import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { OpenSpec, TaskSummary } from '../shared/api';
import type { Route } from '../shared/router';
import { DEFAULT_WORK_PARAMS } from '../shared/work-address';
import { PainelShell, type PainelShellProps } from './painel-shell';

afterEach(cleanup);

// O jsdom não implementa o matchMedia: a largura vem de um falso controlado pelo teste.
let compact = false;
const listeners = new Set<() => void>();

function setCompact(value: boolean) {
  act(() => {
    compact = value;
    for (const listener of listeners) listener();
  });
}

// O jsdom não implementa o diálogo nativo: o falso só liga e desliga o atributo `open`.
function stubDialog() {
  HTMLDialogElement.prototype.showModal = function (this: HTMLDialogElement) {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function (this: HTMLDialogElement) {
    this.removeAttribute('open');
  };
}

beforeEach(() => {
  stubDialog();
  compact = false;
  listeners.clear();
  history.replaceState(null, '', '/');
  vi.spyOn(console, 'warn').mockImplementation(() => undefined);
  vi.stubGlobal('matchMedia', (query: string) => ({
    media: query,
    get matches() {
      return compact;
    },
    addEventListener: (_: string, listener: () => void) => listeners.add(listener),
    removeEventListener: (_: string, listener: () => void) => listeners.delete(listener),
  }));
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function spec(id: string, parent: string | undefined, tasks: Array<[string, string]>): OpenSpec {
  return {
    meta: { id, title: id, parent } as OpenSpec['meta'],
    plan: false,
    plan_outdated: false,
    tasks: tasks.map(([taskId, status]) => ({ id: taskId, title: taskId, status }) as TaskSummary),
  };
}

const SPECS = [spec('SPEC-003', 'PRJ-001', [['TASK-01', 'done'], ['TASK-02', 'pending']]), spec('SPEC-004', undefined, [])];
const TASK_ROUTE: Route = { page: 'task', spec: 'SPEC-003', task: 'TASK-02' };
const onThemeChange = vi.fn();

function shell(route: Route, overrides: Partial<PainelShellProps> = {}) {
  return render(
    <PainelShell name="Projeto Loja" icon="" route={route} specs={SPECS} pending={3} theme="light" onThemeChange={onThemeChange} connected {...overrides}>
      <p>Conteúdo</p>
    </PainelShell>,
  );
}

describe('PainelShell em 1280 px', () => {
  it('a marca mostra Vostok e o nome do projeto', () => {
    shell({ page: 'dashboard' });
    const brand = within(screen.getByRole('complementary')).getByRole('link', { name: /Vostok/ });
    expect(brand.textContent).toContain('Projeto Loja');
    expect(brand.getAttribute('href')).toBe('/');
  });

  it('a barra lateral tem só os menus Início e Trabalho, sem subtítulo', () => {
    shell({ page: 'dashboard' });
    const nav = within(screen.getByRole('navigation', { name: 'Principal' }));
    expect(nav.getAllByRole('link')).toHaveLength(2);
    expect(nav.queryByRole('link', { name: 'Configurações' })).toBeNull();
    const work = nav.getByRole('link', { name: /^Trabalho/ });
    expect(work.textContent).toBe('Trabalho');
    expect(work.getAttribute('href')).toBe('/trabalho');
  });

  it('o menu Início mostra o contador de pendências', () => {
    shell({ page: 'dashboard' });
    expect(within(screen.getByRole('link', { name: /^Início/ })).getByText('3')).toBeTruthy();
    cleanup();
    shell({ page: 'dashboard' }, { pending: 0 });
    expect(within(screen.getByRole('link', { name: /^Início/ })).queryByText('0')).toBeNull();
  });

  it.each([
    [{ page: 'dashboard' }, /^Início/],
    [{ page: 'spec', id: 'SPEC-003', view: 'documento' }, /^Trabalho/],
    [TASK_ROUTE, /^Trabalho/],
    [{ page: 'projects' }, /^Trabalho/],
    [{ page: 'documents' }, /^Trabalho/],
    [{ page: 'work', params: DEFAULT_WORK_PARAMS }, /^Trabalho/],
  ] as Array<[Route, RegExp]>)('o menu da rota atual leva aria-current page (%j)', (route, name) => {
    shell(route);
    const nav = screen.getByRole('navigation', { name: 'Principal' });
    expect(within(nav).getByRole('link', { name }).getAttribute('aria-current')).toBe('page');
    expect(nav.querySelectorAll('[aria-current="page"]')).toHaveLength(1);
  });

  it('a lista Em andamento está na barra lateral, abaixo dos menus, e não há árvore', () => {
    shell(TASK_ROUTE);
    const side = screen.getByRole('complementary');
    const list = within(side).getByRole('navigation', { name: 'Em andamento' });
    const nav = within(side).getByRole('navigation', { name: 'Principal' });
    expect(nav.compareDocumentPosition(list) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(screen.queryByRole('tree')).toBeNull();
    expect(screen.queryByText(/Ramo do\s+escopo/)).toBeNull();
  });

  it('a barra tem a mesma lista na home e na página da tarefa, com a spec da tarefa marcada', () => {
    const links = () => within(screen.getByRole('navigation', { name: 'Em andamento' })).getAllByRole('link');
    const summary = () => links().map((link) => [link.getAttribute('href'), link.textContent]);
    shell({ page: 'dashboard' });
    const home = summary();
    for (const link of links()) expect(link.hasAttribute('aria-current')).toBe(false);
    cleanup();
    shell(TASK_ROUTE);
    expect(summary()).toEqual(home);
    const current = links().find((link) => link.getAttribute('href') === '/specs/SPEC-003');
    expect(current?.getAttribute('aria-current')).toBe('true');
  });

  it('na página da subtarefa o Trabalho e a spec ficam marcados', () => {
    shell({ page: 'subtask', spec: 'SPEC-003', task: 'TASK-02', subtask: 'SUB-01' });
    const nav = within(screen.getByRole('navigation', { name: 'Principal' }));
    expect(nav.getByRole('link', { name: /^Trabalho/ }).getAttribute('aria-current')).toBe('page');
    const links = within(screen.getByRole('navigation', { name: 'Em andamento' })).getAllByRole('link');
    expect(links.find((link) => link.getAttribute('href') === '/specs/SPEC-003')?.getAttribute('aria-current')).toBe('true');
  });

  it('a trilha mostra o caminho do item a partir de Início e Trabalho', () => {
    shell(TASK_ROUTE);
    const trail = within(screen.getByRole('banner')).getByRole('navigation', { name: 'Trilha' });
    const links = within(trail).getAllByRole('link');
    expect(links.map((link) => link.getAttribute('href'))).toEqual(['/', '/trabalho', '/projetos/PRJ-001', '/specs/SPEC-003']);
    expect(links.map((link) => link.textContent)).toEqual([expect.stringContaining('Início'), expect.stringContaining('Trabalho'), expect.stringContaining('PRJ-001'), expect.stringContaining('SPEC-003')]);
    expect(within(trail).getByText('TASK-02').getAttribute('aria-current')).toBe('page');
    expect(trail.textContent).not.toContain('Repositório');
  });

  it('a barra lateral leva o link Configurações', () => {
    shell({ page: 'dashboard' });
    const link = within(screen.getByRole('complementary')).getByRole('link', { name: 'Configurações' });
    expect(link.getAttribute('href')).toBe('/configuracoes');
  });

  it('o botão de tema troca o tema e não há menu de exibição', async () => {
    const user = userEvent.setup();
    onThemeChange.mockClear();
    shell({ page: 'dashboard' });
    await user.click(screen.getByRole('button', { name: 'Usar o tema escuro' }));
    expect(onThemeChange).toHaveBeenCalledWith('dark');
    expect(screen.queryByRole('button', { name: /Exibição/ })).toBeNull();
    expect(within(screen.getByRole('complementary')).getByRole('link', { name: 'Configurações' }).getAttribute('href')).toBe('/configuracoes');
  });

  it('conectado mostra Ao vivo; Conectando e Reconectando seguem', () => {
    shell({ page: 'dashboard' }, { connected: null });
    expect(screen.getByRole('status').textContent).toContain('Conectando');
    cleanup();
    shell({ page: 'dashboard' }, { connected: true });
    expect(screen.getByRole('status').textContent).toContain('Ao vivo');
    cleanup();
    shell({ page: 'dashboard' }, { connected: false });
    expect(screen.getByRole('status').textContent).toContain('Reconectando');
  });

  it('não há barra inferior nem botão de abrir Em andamento', () => {
    shell(TASK_ROUTE);
    expect(screen.getAllByRole('navigation', { name: 'Principal' })).toHaveLength(1);
    expect(screen.queryByRole('button', { name: 'Abrir Em andamento' })).toBeNull();
  });

  it('sem violação de axe', async () => {
    const { container } = shell(TASK_ROUTE);
    expect((await axe.run(container)).violations).toEqual([]);
  });
});

describe('PainelShell em 400 px', () => {
  beforeEach(() => {
    compact = true;
  });

  it('os menus ficam numa barra inferior', () => {
    shell(TASK_ROUTE);
    const nav = screen.getByRole('navigation', { name: 'Principal' });
    expect(nav.closest('aside')).toBeNull();
    expect(screen.queryByRole('complementary')).toBeNull();
    expect(within(nav).getAllByRole('link').map((link) => link.textContent?.replace(/\s*\d+$/, ''))).toEqual(['Início', 'Trabalho', 'Configurações']);
  });

  it('Configurações é o terceiro destino da barra inferior, leva a /configuracoes e fica marcada na tela dela', () => {
    shell({ page: 'settings' });
    const nav = within(screen.getByRole('navigation', { name: 'Principal' }));
    const settings = nav.getByRole('link', { name: 'Configurações' });
    expect(nav.getAllByRole('link')[2]).toBe(settings);
    expect(settings.getAttribute('href')).toBe('/configuracoes');
    expect(settings.getAttribute('aria-current')).toBe('page');
    expect(nav.getAllByRole('link').filter((link) => link.getAttribute('aria-current') === 'page')).toEqual([settings]);
    cleanup();
    shell(TASK_ROUTE);
    expect(within(screen.getByRole('navigation', { name: 'Principal' })).getByRole('link', { name: 'Configurações' }).getAttribute('aria-current')).toBeNull();
  });

  it('a entrada Configurações da gaveta continua, marcada na tela de Configurações', async () => {
    const user = userEvent.setup();
    shell({ page: 'settings' });
    await user.click(screen.getByRole('button', { name: 'Abrir Em andamento' }));
    const link = within(await screen.findByRole('dialog')).getByRole('link', { name: 'Configurações' });
    expect(link.getAttribute('href')).toBe('/configuracoes');
    expect(link.getAttribute('aria-current')).toBe('page');
  });

  it('a lista Em andamento abre numa gaveta', async () => {
    const user = userEvent.setup();
    shell(TASK_ROUTE);
    expect(screen.queryByRole('navigation', { name: 'Em andamento' })).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Abrir Em andamento' }));
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByRole('navigation', { name: 'Em andamento' })).toBeTruthy();
    expect(within(dialog).getByRole('link', { name: 'Configurações' })).toBeTruthy();
    expect(within(dialog).getAllByText('Em andamento')).toHaveLength(1);
    fireEvent(dialog, new Event('cancel', { cancelable: true }));
    expect(screen.queryByRole('navigation', { name: 'Em andamento' })).toBeNull();
  });

  it('a trilha mostra só o pai e o item atual, e o resto fica no botão Mais níveis', async () => {
    const user = userEvent.setup();
    shell(TASK_ROUTE);
    const banner = within(screen.getByRole('banner'));
    expect(banner.getByRole('button', { name: 'Abrir Em andamento' })).toBeTruthy();
    const trail = banner.getByRole('navigation', { name: 'Trilha' });
    expect(within(trail).getByRole('link', { name: /SPEC-003/ })).toBeTruthy();
    expect(within(trail).getByText('TASK-02').getAttribute('aria-current')).toBe('page');
    expect(within(trail).queryByRole('link', { name: 'Início' })).toBeNull();
    await user.click(within(trail).getByRole('button', { name: 'Mais níveis' }));
    for (const name of [/Início/, /Trabalho/, /PRJ-001/]) expect(within(trail).getByRole('link', { name })).toBeTruthy();
  });

  it('sem violação de axe', async () => {
    const { container } = shell(TASK_ROUTE);
    expect((await axe.run(container)).violations).toEqual([]);
  });
});
