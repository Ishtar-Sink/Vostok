import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { OpenSpec, ProjectSummary, TaskSummary } from '../shared/api';
import type { Route } from '../shared/router';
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

const PROJECTS: ProjectSummary[] = [
  { id: 'PRJ-001', title: 'PRJ-001', status: 'active', created_at: '', archived: false, specs_total: 1, by_status: [], tasks_done: 1, tasks_total: 2 },
];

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
const onToggleTheme = vi.fn();

function shell(route: Route, overrides: Partial<PainelShellProps> = {}) {
  return render(
    <PainelShell name="Loja" icon="" route={route} specs={SPECS} projects={PROJECTS} theme="light" onToggleTheme={onToggleTheme} connected {...overrides}>
      <p>Conteúdo</p>
    </PainelShell>,
  );
}

describe('PainelShell em 1280 px', () => {
  it('a barra lateral tem só os menus Para você e Trabalho', () => {
    shell({ page: 'dashboard' });
    const links = within(screen.getByRole('navigation', { name: 'Principal' })).getAllByRole('link');
    expect(links.map((link) => link.textContent)).toEqual(['Para você', 'Trabalho']);
  });

  it.each([
    [{ page: 'dashboard' }, 'Para você'],
    [{ page: 'spec', id: 'SPEC-003', view: 'documento' }, 'Trabalho'],
    [TASK_ROUTE, 'Trabalho'],
    [{ page: 'projects' }, 'Trabalho'],
    [{ page: 'documents' }, 'Trabalho'],
  ] as Array<[Route, string]>)('o menu da rota atual leva aria-current page (%j)', (route, label) => {
    shell(route);
    const nav = screen.getByRole('navigation', { name: 'Principal' });
    expect(within(nav).getByRole('link', { name: label }).getAttribute('aria-current')).toBe('page');
    expect(nav.querySelectorAll('[aria-current="page"]')).toHaveLength(1);
  });

  it('o subtítulo do menu atual aparece acima da árvore', () => {
    shell({ page: 'dashboard' });
    expect(screen.getByText('O que só você pode fazer agora')).toBeTruthy();
    cleanup();
    shell(TASK_ROUTE);
    const subtitle = screen.getByText('A hierarquia de projetos, specs e tarefas');
    const tree = screen.getByRole('tree', { name: 'Escopo' });
    expect(subtitle.compareDocumentPosition(tree) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('a árvore do escopo está na barra lateral', () => {
    shell(TASK_ROUTE);
    const side = screen.getByRole('complementary');
    expect(within(side).getByRole('tree', { name: 'Escopo' })).toBeTruthy();
  });

  it('a trilha de linhagem está na topbar', () => {
    shell(TASK_ROUTE);
    const trail = within(screen.getByRole('banner')).getByRole('navigation', { name: 'Trilha' });
    expect(within(trail).getAllByRole('link').map((link) => link.textContent)).toEqual(['Trabalho', 'PRJ-001', 'SPEC-003']);
    expect(within(trail).getByText('TASK-02').getAttribute('aria-current')).toBe('page');
  });

  it('a barra lateral leva o link Configurações', () => {
    shell({ page: 'dashboard' });
    const link = within(screen.getByRole('complementary')).getByRole('link', { name: 'Configurações' });
    expect(link.getAttribute('href')).toBe('/configuracoes');
  });

  it('o botão de tema chama onToggleTheme', async () => {
    const user = userEvent.setup();
    onToggleTheme.mockClear();
    shell({ page: 'dashboard' });
    await user.click(screen.getByRole('button', { name: 'Tema escuro' }));
    expect(onToggleTheme).toHaveBeenCalledTimes(1);
  });

  it('o ConnectionStatus mostra Conectando, nada e Reconectando', () => {
    shell({ page: 'dashboard' }, { connected: null });
    expect(screen.getByRole('status').textContent).toContain('Conectando');
    cleanup();
    shell({ page: 'dashboard' }, { connected: true });
    expect(screen.queryByRole('status')).toBeNull();
    cleanup();
    shell({ page: 'dashboard' }, { connected: false });
    expect(screen.getByRole('status').textContent).toContain('Reconectando');
  });

  it('não há barra inferior nem botão de abrir a árvore', () => {
    shell(TASK_ROUTE);
    expect(screen.getAllByRole('navigation', { name: 'Principal' })).toHaveLength(1);
    expect(screen.queryByRole('button', { name: 'Abrir a árvore' })).toBeNull();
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
    expect(within(nav).getAllByRole('link').map((link) => link.textContent)).toEqual(['Para você', 'Trabalho']);
  });

  it('a árvore abre numa gaveta', async () => {
    const user = userEvent.setup();
    shell(TASK_ROUTE);
    expect(screen.queryByRole('tree')).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Abrir a árvore' }));
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByRole('tree', { name: 'Escopo' })).toBeTruthy();
    expect(within(dialog).getByRole('link', { name: 'Configurações' })).toBeTruthy();
    fireEvent(dialog, new Event('cancel', { cancelable: true }));
    expect(screen.queryByRole('tree')).toBeNull();
  });

  it('a trilha continua na topbar', () => {
    shell(TASK_ROUTE);
    expect(within(screen.getByRole('banner')).getByRole('navigation', { name: 'Trilha' })).toBeTruthy();
  });

  it('sem violação de axe', async () => {
    const { container } = shell(TASK_ROUTE);
    expect((await axe.run(container)).violations).toEqual([]);
  });
});
