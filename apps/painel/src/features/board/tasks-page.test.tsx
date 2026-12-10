import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { BOARD_SECTIONS } from '../../shared/status';
const task = (id: string, status: string, over: object = {}) => ({ id, title: `Título ${id}`, status, wave: '1', profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', last_outcome: null, ...over });
const meta = (id: string, status = 'planned') => ({ id, title: `Spec ${id}`, status, type: 'feature', author: 'ana', created_at: '2026-01-02', updated_at: '2026-01-03', refined_at: '', approved_at: '2026-01-04', adjustments: '' });
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
function mockFetch(handler: (url: string, init?: RequestInit) => Response | Promise<Response>) {
  const fn = vi.fn((url: string, init?: RequestInit) => Promise.resolve(handler(url, init)));
  vi.stubGlobal('fetch', fn);
  return fn;
}
beforeAll(() => {
  Element.prototype.scrollIntoView = vi.fn();
  HTMLDialogElement.prototype.showModal = function showModal() { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close() { this.removeAttribute('open'); };
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); localStorage.clear(); history.replaceState(null, '', '/'); });
beforeEach(() => {
  localStorage.setItem('vostok.quadro.raias', JSON.stringify(BOARD_SECTIONS.map((section) => section.id)));
  localStorage.setItem('vostok.quadro.sentido', 'fluxo');
});
import { TasksPage } from './tasks-page';

const fieldOf = (field: string) => document.getElementById((screen.getByText(field, { selector: 'label' }) as HTMLLabelElement).htmlFor) as HTMLElement;
const choose = async (field: string, option: RegExp | string) => { await userEvent.click(fieldOf(field)); await userEvent.click(screen.getByRole('option', { name: option })); };
const shown = (field: string) => fieldOf(field).textContent;
const openMenu = async () => { fireEvent.click(await screen.findByRole('button', { name: 'Opções do quadro' })); };

describe('TasksPage', () => {
  const overview = { project: 'p', archived: [], specs: [
    { meta: meta('SPEC-001'), plan: false, plan_outdated: false, tasks: [task('TASK-01', 'pending')] },
    { meta: meta('SPEC-002'), plan: false, plan_outdated: false, tasks: [task('TASK-07', 'pending')] },
  ] };

  it('filters the board by spec', async () => {
    mockFetch(() => json(overview));
    render(<TasksPage version={0} />);
    expect(await screen.findByText('Título TASK-07')).toBeTruthy();
    await choose('Spec', /SPEC-001/);
    expect(screen.queryByText('Título TASK-07')).toBeNull();
    expect(screen.getByText('Título TASK-01')).toBeTruthy();
  });

  it('a spec é escolhida numa lista, com a contagem de tarefas de cada uma', async () => {
    mockFetch(() => json(overview));
    render(<TasksPage version={0} />);
    await screen.findByText('Título TASK-07');
    await userEvent.click(fieldOf('Spec'));
    expect(screen.getAllByRole('option').map((item) => item.textContent)).toEqual(['Todas (2)', 'SPEC-001 (1)', 'SPEC-002 (1)']);
  });

  it('lê a spec do endereço e mostra no título', async () => {
    history.replaceState(null, '', '/tarefas?spec=SPEC-002');
    mockFetch(() => json(overview));
    render(<TasksPage version={0} />);
    expect(await screen.findByText('Título TASK-07')).toBeTruthy();
    expect(screen.queryByText('Título TASK-01')).toBeNull();
    expect(shown('Spec')).toContain('SPEC-002');
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Trabalho');
    expect(screen.getByText('Spec SPEC-002')).toBeTruthy();
  });

  it('grava a spec escolhida no endereço sem criar entrada no histórico', async () => {
    mockFetch(() => json(overview));
    render(<TasksPage version={0} />);
    await screen.findByText('Título TASK-07');
    const before = history.length;
    await choose('Spec', /SPEC-001/);
    expect(location.search).toBe('?spec=SPEC-001');
    expect(history.length).toBe(before);
    await choose('Spec', /^Todas/);
    expect(location.search).toBe('');
  });

  it('avisa quando a spec do endereço não existe', async () => {
    history.replaceState(null, '', '/tarefas?spec=SPEC-999');
    mockFetch(() => json(overview));
    render(<TasksPage version={0} />);
    expect(await screen.findByText('Spec não encontrada')).toBeTruthy();
    expect(screen.getByText(/SPEC-999/, { selector: 'p' })).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Ver todas as specs' }));
    expect(location.search).toBe('');
    expect(await screen.findByText('Título TASK-01')).toBeTruthy();
    expect(screen.getByText('Título TASK-07')).toBeTruthy();
  });

  it('conta na faixa só o que o filtro de spec deixa, agrupado por onda', async () => {
    history.replaceState(null, '', '/tarefas?spec=SPEC-001');
    localStorage.setItem('vostok.quadro.agrupamento', 'onda');
    const waved = { ...overview, specs: [
      { ...overview.specs[0], tasks: [task('TASK-01', 'pending', { wave: '1' }), task('TASK-02', 'pending', { wave: '1' })] },
      { ...overview.specs[1], tasks: [task('TASK-07', 'pending', { wave: '2' })] },
    ] };
    mockFetch(() => json(waved));
    render(<TasksPage version={0} />);
    const strip = await screen.findByRole('navigation', { name: 'Contagem do quadro' });
    expect(within(strip).getAllByRole('button').map((button) => button.textContent)).toEqual(['Onda 12']);
  });

  it('shows the error state', async () => {
    mockFetch(() => new Response('x', { status: 500 }));
    render(<TasksPage version={0} />);
    expect(await screen.findByRole('button', { name: 'Tentar de novo' })).toBeTruthy();
  });
});

describe('TasksPage com seletores', () => {
  const overview = { project: 'p', archived: [], specs: [
    { meta: meta('SPEC-001'), plan: false, plan_outdated: false, tasks: [task('TASK-01', 'pending', { wave: '1', persona: 'dev' }), task('TASK-02', 'pending', { wave: '2', persona: 'dev' }), task('TASK-03', 'pending', { wave: '2', persona: 'qa' })] },
    { meta: meta('SPEC-002'), plan: false, plan_outdated: false, tasks: [task('TASK-07', 'pending', { wave: '2', persona: 'dev' })] },
  ] };
  const pick = (name: string, label: string) => choose(name, label);
  const value = (name: string) => shown(name);
  const open = async () => { mockFetch(() => json(overview)); render(<TasksPage version={0} />); await openMenu(); };

  it('soma os filtros de spec, onda e persona', async () => {
    await open();
    await choose('Spec', /SPEC-001/);
    await pick('Onda', 'Onda 2');
    await pick('Persona', 'dev');
    expect(screen.getByText('Título TASK-02')).toBeTruthy();
    expect(screen.queryByText('Título TASK-01')).toBeNull();
    expect(screen.queryByText('Título TASK-03')).toBeNull();
    expect(screen.queryByText('Título TASK-07')).toBeNull();
  });

  it('mostra o estado vazio com os filtros visíveis', async () => {
    await open();
    await choose('Spec', /SPEC-002/);
    await pick('Persona', 'qa');
    expect(screen.getByText('Nenhuma tarefa com esses filtros')).toBeTruthy();
    expect(screen.getByText('Persona', { selector: 'label' })).toBeTruthy();
  });

  it('guarda e restaura as escolhas do quadro', async () => {
    await open();
    await pick('Agrupar por', 'Onda');
    await pick('Ordenar por', 'Spec');
    await pick('Onda', 'Onda 2');
    await pick('Persona', 'dev');
    expect(localStorage.getItem('vostok.quadro.agrupamento')).toBe('onda');
    expect(localStorage.getItem('vostok.quadro.ordem')).toBe('spec');
    expect(localStorage.getItem('vostok.quadro.onda')).toBe('2');
    expect(localStorage.getItem('vostok.quadro.persona')).toBe('dev');
    cleanup();
    await open();
    expect([value('Agrupar por'), value('Ordenar por'), value('Onda'), value('Persona')]).toEqual(['Onda', 'Spec', 'Onda 2', 'dev']);
  });

  it('abre com os padrões quando o localStorage falha', async () => {
    const blocked = () => { throw new Error('bloqueado'); };
    vi.stubGlobal('localStorage', { getItem: blocked, setItem: blocked, clear: () => undefined });
    await open();
    expect([value('Agrupar por'), value('Ordenar por'), value('Onda'), value('Persona')]).toEqual(['Etapa', 'Número', 'Todas', 'Todas']);
    await pick('Agrupar por', 'Spec');
    expect(screen.getByRole('region', { name: 'SPEC-001' })).toBeTruthy();
  });

  it('usa o padrão com valor desconhecido guardado', async () => {
    localStorage.setItem('vostok.quadro.agrupamento', 'acao');
    localStorage.setItem('vostok.quadro.ordem', 'x');
    await open();
    expect([value('Agrupar por'), value('Ordenar por')]).toEqual(['Etapa', 'Número']);
  });
});

describe('TasksPage com o seletor de visualização', () => {
  const overview = { project: 'p', archived: [], specs: [
    { meta: meta('SPEC-001'), plan: false, plan_outdated: false, tasks: [task('TASK-01', 'pending', { wave: '1', persona: 'dev' }), task('TASK-02', 'pending', { wave: '2', persona: 'dev' }), task('TASK-03', 'pending', { wave: '2', persona: 'qa' })] },
  ] };
  const open = async () => { mockFetch(() => json(overview)); render(<TasksPage version={0} />); await openMenu(); };
  const switcher = () => within(screen.getByRole('group', { name: 'Visualização' }));
  const pressed = (name: string) => switcher().getByRole('button', { name }).getAttribute('aria-pressed');

  it('troca para blocos, esconde o Agrupar por e lembra a escolha ao recarregar', async () => {
    await open();
    expect(pressed('Lista')).toBe('true');
    fireEvent.click(switcher().getByRole('button', { name: 'Blocos' }));
    expect(pressed('Blocos')).toBe('true');
    expect(localStorage.getItem('vostok.quadro.visualizacao')).toBe('blocos');
    expect(screen.getByRole('region', { name: /^A seguir/ })).toBeTruthy();
    expect(screen.queryByText('Agrupar por', { selector: 'label' })).toBeNull();
    cleanup();
    await open();
    expect(pressed('Blocos')).toBe('true');
    expect(screen.getByRole('region', { name: /^A seguir/ })).toBeTruthy();
  });

  it('volta à lista com uma visualização salva que não existe', async () => {
    localStorage.setItem('vostok.quadro.visualizacao', 'quadro');
    await open();
    expect(pressed('Lista')).toBe('true');
    expect(screen.getByText('Agrupar por', { selector: 'label' })).toBeTruthy();
    expect(document.querySelector('section[data-block]')).toBeNull();
  });

  it('abre na lista quando o localStorage falha', async () => {
    const blocked = () => { throw new Error('bloqueado'); };
    vi.stubGlobal('localStorage', { getItem: blocked, setItem: blocked, clear: () => undefined });
    await open();
    expect(pressed('Lista')).toBe('true');
    expect(() => fireEvent.click(switcher().getByRole('button', { name: 'Blocos' }))).not.toThrow();
    expect(screen.getByRole('region', { name: /^Agora/ })).toBeTruthy();
  });

  it('mantém os filtros de spec, onda e persona nos blocos', async () => {
    await open();
    fireEvent.click(switcher().getByRole('button', { name: 'Blocos' }));
    await choose('Persona', 'qa');
    expect(screen.getByText('Título TASK-03')).toBeTruthy();
    expect(screen.queryByText('Título TASK-01')).toBeNull();
  });
});

describe('TasksPage na tela Trabalho', () => {
  const overview = { project: 'p', archived: [], specs: [{ meta: meta('SPEC-001'), plan: false, plan_outdated: false, tasks: [task('TASK-01', 'pending')] }] };

  it('a vista Quadro está marcada', async () => {
    mockFetch(() => json(overview));
    render(<TasksPage version={0} />);
    const link = await screen.findByRole('link', { name: 'Quadro' });
    expect(link.getAttribute('aria-current')).toBe('page');
  });

  it('a frase diz que o quadro só lê', async () => {
    mockFetch(() => json(overview));
    render(<TasksPage version={0} />);
    expect(await screen.findByText(/O quadro só lê/)).toBeTruthy();
  });

  it('Arquivadas mostra que o quadro não tem as tarefas das specs arquivadas', async () => {
    mockFetch(() => json(overview));
    render(<TasksPage version={0} />);
    await screen.findByText('Título TASK-01');
    fireEvent.click(screen.getByRole('button', { name: 'Arquivadas' }));
    expect(screen.getByText('Sem tarefas das specs arquivadas')).toBeTruthy();
    expect(screen.queryByText('Título TASK-01')).toBeNull();
  });
});
