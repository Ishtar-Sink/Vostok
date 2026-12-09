import { cleanup, fireEvent, render, screen, within } from '@testing-library/preact';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { Board } from './board';
import { BOARD_SECTIONS, statusLabel } from '../../shared/status';
import { TasksPage } from './tasks-page';

const task = (id: string, status: string, over: object = {}) => ({ id, title: `Título ${id}`, status, wave: '1', profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', last_outcome: null, ...over });
const meta = (id: string, status = 'planned') => ({ id, title: `Spec ${id}`, status, type: 'feature', author: 'ana', created_at: '2026-01-02', updated_at: '2026-01-03', refined_at: '', approved_at: '2026-01-04', adjustments: '' });
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
function mockFetch(handler: (url: string, init?: RequestInit) => Response | Promise<Response>) {
  const fn = vi.fn((url: string, init?: RequestInit) => Promise.resolve(handler(url, init)));
  vi.stubGlobal('fetch', fn);
  return fn;
}
beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function showModal() { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close() { this.removeAttribute('open'); };
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); localStorage.clear(); history.replaceState(null, '', '/'); });
beforeEach(() => {
  localStorage.setItem('vostok.quadro.raias', JSON.stringify(BOARD_SECTIONS.map((section) => section.id)));
  localStorage.setItem('vostok.quadro.sentido', 'fluxo');
});

describe('Board', () => {
  it('mostra a cor de status nas colunas do fluxo', () => {
    const { container } = render(<Board tasks={[]} />);
    const tone = (column: string) => container.querySelector(`section[data-column="${column}"] header [data-tone]`);
    const expected: Record<string, string> = { ready: 'success', running: 'info', executed: 'success', validating: 'accent', blocked: 'warning', done: 'success' };
    for (const [column, value] of Object.entries(expected)) {
      expect(tone(column)?.getAttribute('data-tone')).toBe(value);
      expect(tone(column)?.getAttribute('aria-hidden')).toBe('true');
    }
    expect(tone('pending')).toBeNull();
    expect(tone('approved')).toBeNull();
  });

  it('mostra o título com aspas como veio', () => {
    render(<Board tasks={[{ ...task('TASK-02', 'in_progress', { title: 'Separar a coluna "Em validação" no quadro' }), spec: 'SPEC-001' }]} />);
    expect(screen.getByText('Separar a coluna "Em validação" no quadro')).toBeTruthy();
  });

  it('groups the cards by status column and flags waiting dependencies', () => {
    const tasks = [
      { ...task('TASK-01', 'done'), spec: 'SPEC-001' },
      { ...task('TASK-02', 'approved', { depends_on: '[TASK-01]' }), spec: 'SPEC-001' },
      { ...task('TASK-03', 'approved', { depends_on: '[TASK-09]' }), spec: 'SPEC-001' },
    ];
    render(<Board tasks={tasks} />);
    expect(within(screen.getByRole('region', { name: 'Prontas para execução' })).getByText('Título TASK-02')).toBeTruthy();
    expect(screen.getByText('Depende de TASK-09')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Concluídas' }));
    expect(screen.getByRole('link', { name: /TASK-01/ }).getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-01');
  });

  it('separa em validação de em execução', () => {
    const tasks = [
      { ...task('TASK-04', 'in_progress'), spec: 'SPEC-001' },
      { ...task('TASK-05', 'validating'), spec: 'SPEC-001' },
    ];
    const { container } = render(<Board tasks={tasks} />);
    const columns = Array.from(container.querySelectorAll('section[data-column]'));
    expect(columns.map((column) => column.querySelector('h3')?.textContent)).toEqual(['Para aprovar', 'Aprovadas', 'Prontas para execução', 'Na fila', 'Em execução', 'Aguardando conferência', 'Prontas para finalizar', 'Em validação', 'Bloqueadas', 'Concluídas', 'Canceladas']);
    expect(within(columns[4] as HTMLElement).getByText('Título TASK-04')).toBeTruthy();
    expect(within(columns[7] as HTMLElement).getByText('Título TASK-05')).toBeTruthy();
  });
});

describe('TasksPage', () => {
  const overview = { project: 'p', archived: [], specs: [
    { meta: meta('SPEC-001'), plan: false, plan_outdated: false, tasks: [task('TASK-01', 'pending')] },
    { meta: meta('SPEC-002'), plan: false, plan_outdated: false, tasks: [task('TASK-07', 'pending')] },
  ] };

  it('filters the board by spec', async () => {
    mockFetch(() => json(overview));
    render(<TasksPage version={0} />);
    expect(await screen.findByText('Título TASK-07')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /SPEC-001/ }));
    expect(screen.queryByText('Título TASK-07')).toBeNull();
    expect(screen.getByText('Título TASK-01')).toBeTruthy();
  });

  it('lê a spec do endereço e mostra no título', async () => {
    history.replaceState(null, '', '/tarefas?spec=SPEC-002');
    mockFetch(() => json(overview));
    render(<TasksPage version={0} />);
    expect(await screen.findByText('Título TASK-07')).toBeTruthy();
    expect(screen.queryByText('Título TASK-01')).toBeNull();
    expect(screen.getByRole('button', { name: /SPEC-002/ }).getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByRole('heading', { level: 1 }).textContent).toContain('SPEC-002');
  });

  it('grava a spec escolhida no endereço sem criar entrada no histórico', async () => {
    mockFetch(() => json(overview));
    render(<TasksPage version={0} />);
    await screen.findByText('Título TASK-07');
    const before = history.length;
    fireEvent.click(screen.getByRole('button', { name: /SPEC-001/ }));
    expect(location.search).toBe('?spec=SPEC-001');
    expect(history.length).toBe(before);
    fireEvent.click(screen.getByRole('button', { name: /^Todas/ }));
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

describe('Board por onda', () => {
  const waves = [
    { ...task('TASK-01', 'validating'), spec: 'SPEC-001' },
    { ...task('TASK-02', 'approved'), spec: 'SPEC-001' },
    { ...task('TASK-03', 'approved', { wave: '2', depends_on: '[TASK-01]' }), spec: 'SPEC-001' },
  ];

  it('agrupa as aprovadas por onda com o estado', () => {
    render(<Board tasks={waves} />);
    const wave1 = within(screen.getByRole('group', { name: 'Onda 1' }));
    expect(wave1.getByText('em execução')).toBeTruthy();
    expect(wave1.getByText('Título TASK-02')).toBeTruthy();
    const wave2 = within(screen.getByRole('group', { name: 'Onda 2' }));
    expect(wave2.queryByText('em execução')).toBeNull();
    expect(wave2.getByText('Título TASK-03')).toBeTruthy();
  });

  it('mostra a onda em execução', () => {
    render(<Board tasks={[{ ...task('TASK-01', 'in_progress'), spec: 'SPEC-001' }, { ...task('TASK-04', 'approved', { depends_on: '[TASK-09]' }), spec: 'SPEC-001' }]} />);
    const wave1 = within(screen.getByRole('group', { name: 'Onda 1' }));
    expect(wave1.getByText('em execução')).toBeTruthy();
  });

  it('mostra a spec no grupo do quadro de todas as specs', () => {
    render(<Board tasks={waves} showSpec />);
    expect(screen.getByRole('group', { name: 'SPEC-001 · Onda 1' })).toBeTruthy();
  });
});

describe('Board em listas', () => {
  const t = (id: string, status: string, over: object = {}) => ({ ...task(id, status, over), spec: 'SPEC-001' });
  const section = (name: string) => within(screen.getByRole('region', { name }));

  it('mostra onze seções sem raia lado a lado, com Nenhuma nas vazias', () => {
    const { container } = render(<Board tasks={[]} />);
    const sections = Array.from(container.querySelectorAll('section[data-column]'));
    expect(sections.map((s) => s.querySelector('h3')?.textContent)).toEqual(['Para aprovar', 'Aprovadas', 'Prontas para execução', 'Na fila', 'Em execução', 'Aguardando conferência', 'Prontas para finalizar', 'Em validação', 'Bloqueadas', 'Concluídas', 'Canceladas']);
    expect(screen.getAllByText('Nenhuma')).toHaveLength(11);
  });

  it('separa Prontas de Aprovadas', () => {
    render(<Board tasks={[t('TASK-A', 'approved'), t('TASK-B', 'approved', { depends_on: '[TASK-C]' }), t('TASK-C', 'in_progress')]} />);
    const prontas = section('Prontas para execução');
    expect(prontas.getByText('Título TASK-A')).toBeTruthy();
    const aprovadas = section('Aprovadas');
    expect(aprovadas.getByText('Título TASK-B')).toBeTruthy();
    expect(aprovadas.getByText('Depende de TASK-C')).toBeTruthy();
    expect(aprovadas.queryAllByRole('button')).toHaveLength(0);
  });

  it('mantém em Aprovadas quem espera dependência que não existe', () => {
    render(<Board tasks={[t('TASK-B', 'approved', { depends_on: '[TASK-99]' })]} />);
    const aprovadas = section('Aprovadas');
    expect(aprovadas.getByText('Depende de TASK-99')).toBeTruthy();
    expect(aprovadas.queryAllByRole('button')).toHaveLength(0);
  });

  it('passa a tarefa para Prontas ao terminar a espera, sem recarregar', () => {
    const before = [t('TASK-B', 'approved', { depends_on: '[TASK-C]' }), t('TASK-C', 'in_progress')];
    const { rerender } = render(<Board tasks={before} />);
    const aprovadas = screen.getByRole('region', { name: 'Aprovadas' });
    expect(within(aprovadas).getByText('Título TASK-B')).toBeTruthy();
    rerender(<Board tasks={[before[0], { ...before[1], status: 'done' }]} />);
    expect(screen.getByRole('region', { name: 'Aprovadas' })).toBe(aprovadas);
    expect(within(aprovadas).queryByText('Título TASK-B')).toBeNull();
    expect(section('Prontas para execução').getByText('Título TASK-B')).toBeTruthy();
  });

  it('abre Concluídas recolhida, com a contagem, e expande', () => {
    const tasks = [t('TASK-01', 'done'), t('TASK-02', 'done')];
    const { rerender } = render(<Board tasks={tasks} />);
    const toggle = screen.getByRole('button', { name: 'Concluídas' });
    expect(toggle.getAttribute('aria-expanded')).toBe('false');
    expect(within(screen.getByRole('region', { name: 'Concluídas' })).getByText('2')).toBeTruthy();
    expect(screen.queryByText('Título TASK-01')).toBeNull();
    toggle.focus();
    fireEvent.click(toggle);
    expect(screen.getByRole('button', { name: 'Concluídas' }).getAttribute('aria-expanded')).toBe('true');
    expect(screen.getByText('Título TASK-01')).toBeTruthy();
    expect(screen.getByText('Título TASK-02')).toBeTruthy();
    rerender(<Board tasks={[...tasks]} />);
    expect(screen.getByRole('button', { name: 'Concluídas' }).getAttribute('aria-expanded')).toBe('true');
  });

  it('mostra Nenhuma em Concluídas vazia, sem botão de expandir', () => {
    render(<Board tasks={[]} />);
    expect(screen.queryByRole('button', { name: 'Concluídas' })).toBeNull();
    expect(section('Concluídas').getByText('Nenhuma')).toBeTruthy();
  });

  it('põe o selo em execução só no grupo da própria onda', () => {
    render(<Board tasks={[t('TASK-01', 'in_progress'), t('TASK-02', 'approved'), t('TASK-03', 'approved', { wave: '2', depends_on: '[TASK-01]' })]} />);
    expect(within(screen.getByRole('group', { name: 'Onda 1' })).getByText('em execução')).toBeTruthy();
    expect(within(screen.getByRole('group', { name: 'Onda 2' })).queryByText('em execução')).toBeNull();
  });

  it('agrupa sem onda', () => {
    render(<Board tasks={[t('TASK-01', 'approved', { wave: '' }), t('TASK-02', 'approved', { wave: '' }), t('TASK-03', 'approved', { wave: '2' })]} />);
    const group = within(screen.getByRole('group', { name: 'Sem onda' }));
    expect(group.getByText('Título TASK-01')).toBeTruthy();
    expect(group.getByText('Título TASK-02')).toBeTruthy();
    const names = screen.getAllByRole('group').map((g) => g.getAttribute('aria-label'));
    expect(names).toEqual(['Onda 2', 'Sem onda']);
  });

  it('esconde onda, perfil e persona vazios no cartão', () => {
    const { container, rerender } = render(<Board tasks={[t('TASK-01', 'pending', { wave: '', profile: '', persona: '' })]} />);
    expect(container.textContent).not.toMatch(/onda/);
    expect(container.textContent).not.toContain('·');
    rerender(<Board tasks={[t('TASK-01', 'pending', { wave: '', profile: 'padrao', persona: '' })]} />);
    expect(screen.getByText('padrao')).toBeTruthy();
    expect(container.textContent).not.toContain('·');
  });

  it('mostra as tarefas que faltam com a onda, com as concluídas recolhidas', () => {
    render(<Board tasks={[t('TASK-01', 'done'), t('TASK-02', 'in_progress'), t('TASK-03', 'approved', { wave: '2', depends_on: '[TASK-02]' })]} />);
    expect(within(screen.getByRole('region', { name: 'Concluídas' })).getByText('1')).toBeTruthy();
    expect(screen.queryByText('Título TASK-01')).toBeNull();
    expect(within(section('Em execução').getByText('Título TASK-02').closest('li') as HTMLElement).getByText('onda 1')).toBeTruthy();
    const approved = section('Aprovadas').getByText('Título TASK-03').closest('li') as HTMLElement;
    expect(within(approved).getByText('onda 2')).toBeTruthy();
  });

  it('não mostra botão de execução nem selo do agente', () => {
    render(<Board tasks={[t('TASK-01', 'approved'), t('TASK-02', 'approved', { wave: '2' }), t('TASK-03', 'in_progress')]} />);
    expect(screen.queryByRole('button', { name: /^Executar/ })).toBeNull();
    expect(screen.queryByText(/Com o agente/)).toBeNull();
  });
});

describe('Board agrupado e ordenado', () => {
  it('agrupa por Spec e por Onda, com Etapa por padrão', () => {
    const tasks = [
      { ...task('TASK-01', 'approved', { wave: '1' }), spec: 'SPEC-001' },
      { ...task('TASK-02', 'pending', { wave: '2' }), spec: 'SPEC-002' },
    ];
    const { rerender } = render(<Board tasks={tasks} />);
    expect(screen.getByRole('region', { name: 'Para aprovar' })).toBeTruthy();
    rerender(<Board tasks={tasks} group="spec" />);
    expect(screen.getByRole('region', { name: 'SPEC-001' })).toBeTruthy();
    expect(screen.getByRole('region', { name: 'SPEC-002' })).toBeTruthy();
    rerender(<Board tasks={tasks} group="onda" />);
    expect(screen.getByRole('region', { name: 'Onda 1' })).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Onda 2' })).toBeTruthy();
    expect(screen.queryByRole('region', { name: 'Para aprovar' })).toBeNull();
  });

  it('ordena os cartões do grupo por número, spec e onda', () => {
    const tasks = [
      { ...task('TASK-01', 'pending', { wave: '3' }), spec: 'SPEC-002' },
      { ...task('TASK-02', 'pending', { wave: '2' }), spec: 'SPEC-001' },
      { ...task('TASK-10', 'pending', { wave: '1' }), spec: 'SPEC-001' },
    ];
    const hrefs = () => within(screen.getByRole('region', { name: 'Para aprovar' })).getAllByRole('link').map((link) => link.getAttribute('href'));
    const a = '/tarefas/SPEC-002/TASK-01';
    const b = '/tarefas/SPEC-001/TASK-02';
    const c = '/tarefas/SPEC-001/TASK-10';
    const { rerender } = render(<Board tasks={tasks} showSpec order="numero" />);
    expect(hrefs()).toEqual([a, b, c]);
    rerender(<Board tasks={tasks} showSpec order="spec" />);
    expect(hrefs()).toEqual([b, c, a]);
    rerender(<Board tasks={tasks} showSpec order="onda" />);
    expect(hrefs()).toEqual([c, b, a]);
  });

  it('mostra a etapa no cartão fora do agrupamento por Etapa', () => {
    const tasks = [{ ...task('TASK-01', 'pending'), spec: 'SPEC-001' }];
    const { rerender } = render(<Board tasks={tasks} group="spec" />);
    expect(screen.getByText(statusLabel('pending'))).toBeTruthy();
    rerender(<Board tasks={tasks} />);
    expect(within(screen.getByRole('region', { name: 'Para aprovar' })).queryByText(statusLabel('pending'))).toBeNull();
  });
});

describe('TasksPage com seletores', () => {
  const overview = { project: 'p', archived: [], specs: [
    { meta: meta('SPEC-001'), plan: false, plan_outdated: false, tasks: [task('TASK-01', 'pending', { wave: '1', persona: 'dev' }), task('TASK-02', 'pending', { wave: '2', persona: 'dev' }), task('TASK-03', 'pending', { wave: '2', persona: 'qa' })] },
    { meta: meta('SPEC-002'), plan: false, plan_outdated: false, tasks: [task('TASK-07', 'pending', { wave: '2', persona: 'dev' })] },
  ] };
  const pick = (name: string, value: string) => fireEvent.change(screen.getByRole('combobox', { name }), { target: { value } });
  const value = (name: string) => (screen.getByRole('combobox', { name }) as HTMLSelectElement).value;
  const open = async () => { mockFetch(() => json(overview)); render(<TasksPage version={0} />); await screen.findByRole('combobox', { name: 'Agrupar por' }); };

  it('soma os filtros de spec, onda e persona', async () => {
    await open();
    fireEvent.click(screen.getByRole('button', { name: /SPEC-001/ }));
    pick('Onda', '2');
    pick('Persona', 'dev');
    expect(screen.getByText('Título TASK-02')).toBeTruthy();
    expect(screen.queryByText('Título TASK-01')).toBeNull();
    expect(screen.queryByText('Título TASK-03')).toBeNull();
    expect(screen.queryByText('Título TASK-07')).toBeNull();
  });

  it('mostra o estado vazio com os filtros visíveis', async () => {
    await open();
    fireEvent.click(screen.getByRole('button', { name: /SPEC-002/ }));
    pick('Persona', 'qa');
    expect(screen.getByText('Nenhuma tarefa com esses filtros')).toBeTruthy();
    expect(screen.getByRole('combobox', { name: 'Persona' })).toBeTruthy();
  });

  it('guarda e restaura as escolhas do quadro', async () => {
    await open();
    pick('Agrupar por', 'onda');
    pick('Ordenar por', 'spec');
    pick('Onda', '2');
    pick('Persona', 'dev');
    expect(localStorage.getItem('vostok.quadro.agrupamento')).toBe('onda');
    expect(localStorage.getItem('vostok.quadro.ordem')).toBe('spec');
    expect(localStorage.getItem('vostok.quadro.onda')).toBe('2');
    expect(localStorage.getItem('vostok.quadro.persona')).toBe('dev');
    cleanup();
    await open();
    expect([value('Agrupar por'), value('Ordenar por'), value('Onda'), value('Persona')]).toEqual(['onda', 'spec', '2', 'dev']);
  });

  it('abre com os padrões quando o localStorage falha', async () => {
    const blocked = () => { throw new Error('bloqueado'); };
    vi.stubGlobal('localStorage', { getItem: blocked, setItem: blocked, clear: () => undefined });
    await open();
    expect([value('Agrupar por'), value('Ordenar por'), value('Onda'), value('Persona')]).toEqual(['etapa', 'numero', 'todas', 'todas']);
    pick('Agrupar por', 'spec');
    expect(screen.getByRole('region', { name: 'SPEC-001' })).toBeTruthy();
  });

  it('usa o padrão com valor desconhecido guardado', async () => {
    localStorage.setItem('vostok.quadro.agrupamento', 'acao');
    localStorage.setItem('vostok.quadro.ordem', 'x');
    await open();
    expect([value('Agrupar por'), value('Ordenar por')]).toEqual(['etapa', 'numero']);
  });
});

describe('Esperas no cartão', () => {
  const t = (id: string, status: string, over: object = {}) => ({ ...task(id, status, over), spec: 'SPEC-001' });
  const card = (id: string) => within(screen.getByRole('link', { name: new RegExp(id) }));
  const waits = { waiting_on: '[TASK-03]', waiting_reason: 'motivo', closes_after: '[TASK-12]', depends_on: '[TASK-01]' };

  it('mostra Espera, Fecha depois de e Depende de em textos distintos', () => {
    render(<Board tasks={[t('TASK-01', 'in_progress'), t('TASK-12', 'in_progress'), t('TASK-05', 'approved', waits)]} />);
    const espera = card('TASK-05').getByText('Espera TASK-03: motivo');
    const fecha = card('TASK-05').getByText('Fecha depois de TASK-12');
    const depende = card('TASK-05').getByText('Depende de TASK-01');
    expect(new Set([espera, fecha, depende]).size).toBe(3);
  });

  it('esconde Fecha depois de quando a tarefa já está concluída', () => {
    render(<Board tasks={[t('TASK-01', 'in_progress'), t('TASK-12', 'done'), t('TASK-05', 'approved', waits)]} />);
    expect(card('TASK-05').queryByText(/Fecha depois de/)).toBeNull();
  });

  it('não mostra espera na tarefa concluída sem waiting_on', () => {
    render(<Board tasks={[t('TASK-05', 'done', { waiting_on: '[]', closes_after: '[]', depends_on: '[TASK-01]' })]} />);
    fireEvent.click(screen.getByRole('button', { name: 'Concluídas' }));
    expect(card('TASK-05').queryByText(/^Espera/)).toBeNull();
    expect(card('TASK-05').queryByText(/Fecha depois de/)).toBeNull();
    expect(card('TASK-05').queryByText(/Depende de/)).toBeNull();
  });

  it('abre como hoje sem os campos novos', () => {
    render(<Board tasks={[t('TASK-05', 'approved')]} />);
    expect(card('TASK-05').getByText('Título TASK-05')).toBeTruthy();
    expect(card('TASK-05').queryByText(/^Espera|Fecha depois de|Depende de/)).toBeNull();
  });
});

describe('Prontas para finalizar', () => {
  const t = (id: string, status: string, over: object = {}) => ({ ...task(id, status, over), spec: 'SPEC-001' });

  it('põe a tarefa executed na coluna Prontas para finalizar', () => {
    const { container } = render(<Board tasks={[t('TASK-04', 'in_progress'), t('TASK-06', 'executed')]} />);
    expect(within(container.querySelector('section[data-column="executed"]') as HTMLElement).getByText('Título TASK-06')).toBeTruthy();
    expect(within(container.querySelector('section[data-column="running"]') as HTMLElement).getByText('Título TASK-04')).toBeTruthy();
  });

  it('mostra o badge pronta para finalizar', () => {
    render(<Board tasks={[t('TASK-06', 'executed')]} group="spec" />);
    expect(screen.getByText('pronta para finalizar')).toBeTruthy();
  });

  it('põe a tarefa queued na raia Na fila', () => {
    const { container } = render(<Board tasks={[t('TASK-02', 'queued')]} />);
    expect(within(container.querySelector('section[data-column="queued"]') as HTMLElement).getByText('Título TASK-02')).toBeTruthy();
    expect(within(container.querySelector('section[data-column="running"]') as HTMLElement).queryByText('Título TASK-02')).toBeNull();
  });

  it('põe a tarefa awaiting_review na raia Aguardando conferência', () => {
    const { container } = render(<Board tasks={[t('TASK-01', 'awaiting_review')]} />);
    expect(within(container.querySelector('section[data-column="awaiting_review"]') as HTMLElement).getByText('Título TASK-01')).toBeTruthy();
    expect(within(container.querySelector('section[data-column="executed"]') as HTMLElement).queryByText('Título TASK-01')).toBeNull();
  });

  it('mostra o selo com as provas a conferir e leva à conferência', () => {
    render(<Board tasks={[t('TASK-01', 'awaiting_review', { pending_reviews: 2 })]} />);
    expect(screen.getByText('2 a conferir')).toBeTruthy();
    expect(screen.getByRole('link', { name: /Título TASK-01/ }).getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-01#evidencias');
  });

  it('não mostra o selo sem prova a conferir', () => {
    render(<Board tasks={[t('TASK-01', 'executed', { pending_reviews: 0 })]} />);
    expect(screen.queryByText(/a conferir/)).toBeNull();
    expect(screen.getByRole('link', { name: /Título TASK-01/ }).getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-01');
  });

  it('mostra a onda só com tarefas executed como em execução', () => {
    render(<Board tasks={[t('TASK-01', 'executed'), t('TASK-02', 'approved')]} />);
    expect(within(screen.getByRole('group', { name: 'Onda 1' })).getByText('em execução')).toBeTruthy();
  });
});

describe('Filtro de status, ordem e faixa', () => {
  beforeEach(() => localStorage.clear());
  const t = (id: string, status: string, over: object = {}) => ({ ...task(id, status, over), spec: 'SPEC-001' });
  const every = [t('TASK-01', 'pending'), t('TASK-02', 'approved'), t('TASK-03', 'in_progress'), t('TASK-04', 'in_progress'), t('TASK-05', 'executed'), t('TASK-06', 'validating'), t('TASK-07', 'blocked'), t('TASK-08', 'done')];
  const columns = (container: Element) => Array.from(container.querySelectorAll('section[data-column]')).map((column) => column.getAttribute('data-column'));
  const openMenu = () => fireEvent.click(screen.getByRole('button', { name: /^Etapas:/ }));
  const menu = () => within(screen.getByRole('group', { name: 'Etapas' }));
  const checked = (name: string) => (menu().getByRole('checkbox', { name }) as HTMLInputElement).checked;

  it('abre só com as raias ativas', () => {
    const { container } = render(<Board tasks={every} />);
    expect(columns(container)).toEqual(['blocked', 'validating', 'executed', 'awaiting_review', 'running', 'queued']);
    const trigger = screen.getByRole('button', { name: 'Etapas: Ativas' });
    expect(trigger.getAttribute('aria-expanded')).toBe('false');
    fireEvent.click(trigger);
    for (const name of ['Na fila', 'Em execução', 'Aguardando conferência', 'Prontas para finalizar', 'Em validação', 'Bloqueadas']) expect(checked(name)).toBe(true);
    for (const name of ['Para aprovar', 'Aprovadas', 'Prontas para execução', 'Concluídas']) expect(checked(name)).toBe(false);
  });

  it('esconde a raia desmarcada e lembra a seleção ao recarregar', () => {
    render(<Board tasks={every} />);
    openMenu();
    fireEvent.click(menu().getByRole('checkbox', { name: 'Bloqueadas' }));
    expect(screen.queryByRole('region', { name: 'Bloqueadas' })).toBeNull();
    expect(localStorage.getItem('vostok.quadro.raias')).toBe(JSON.stringify(['queued', 'running', 'awaiting_review', 'executed', 'validating']));
    expect(screen.getByRole('button', { name: 'Etapas: 5 de 11' })).toBeTruthy();
    cleanup();
    render(<Board tasks={every} />);
    expect(screen.queryByRole('region', { name: 'Bloqueadas' })).toBeNull();
  });

  it('mostra o quadro vazio com o atalho para as ativas sem nenhuma raia', () => {
    localStorage.setItem('vostok.quadro.raias', '[]');
    const { container } = render(<Board tasks={every} />);
    expect(screen.getByRole('button', { name: 'Etapas: Nenhuma' })).toBeTruthy();
    expect(screen.getByText('Nenhuma raia selecionada')).toBeTruthy();
    expect(container.querySelector('section[data-column]')).toBeNull();
    expect(screen.queryByRole('navigation', { name: 'Contagem do quadro' })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Voltar às raias ativas' }));
    expect(columns(container)).toEqual(['blocked', 'validating', 'executed', 'awaiting_review', 'running', 'queued']);
  });

  it('troca a seleção pelos atalhos Ativas e Todas', () => {
    const { container } = render(<Board tasks={every} />);
    openMenu();
    fireEvent.click(menu().getByRole('button', { name: 'Todas' }));
    expect(columns(container)).toHaveLength(11);
    expect(screen.getByRole('button', { name: 'Etapas: Todas' })).toBeTruthy();
    fireEvent.click(menu().getByRole('button', { name: 'Ativas' }));
    expect(columns(container)).toEqual(['blocked', 'validating', 'executed', 'awaiting_review', 'running', 'queued']);
    expect(screen.getByRole('button', { name: 'Etapas: Ativas' })).toBeTruthy();
  });

  it('abre com as raias ativas quando o localStorage falha ou guarda valor inválido', () => {
    localStorage.setItem('vostok.quadro.raias', 'x');
    const first = render(<Board tasks={every} />);
    expect(columns(first.container)).toHaveLength(6);
    cleanup();
    const blocked = () => { throw new Error('bloqueado'); };
    vi.stubGlobal('localStorage', { getItem: blocked, setItem: blocked, clear: () => undefined });
    const second = render(<Board tasks={every} />);
    expect(columns(second.container)).toEqual(['blocked', 'validating', 'executed', 'awaiting_review', 'running', 'queued']);
    openMenu();
    expect(() => fireEvent.click(menu().getByRole('checkbox', { name: 'Aprovadas' }))).not.toThrow();
  });

  it('mostra as raias da última etapa para a primeira por padrão', () => {
    localStorage.setItem('vostok.quadro.raias', JSON.stringify(BOARD_SECTIONS.map((section) => section.id)));
    const { container } = render(<Board tasks={every} />);
    expect(Array.from(container.querySelectorAll('section[data-column] h3')).map((heading) => heading.textContent)).toEqual(['Canceladas', 'Concluídas', 'Bloqueadas', 'Em validação', 'Prontas para finalizar', 'Aguardando conferência', 'Em execução', 'Na fila', 'Prontas para execução', 'Aprovadas', 'Para aprovar']);
  });

  it('volta à ordem do fluxo pelo controle e lembra a escolha', () => {
    render(<Board tasks={every} />);
    const toggle = screen.getByRole('button', { name: 'Ordem do fluxo' });
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(toggle);
    expect(toggle.getAttribute('aria-pressed')).toBe('true');
    expect(localStorage.getItem('vostok.quadro.sentido')).toBe('fluxo');
    fireEvent.click(toggle);
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    expect(localStorage.getItem('vostok.quadro.sentido')).toBe('invertido');
  });

  it('mostra a contagem de cada raia visível na faixa', () => {
    render(<Board tasks={every} />);
    const strip = screen.getByRole('navigation', { name: 'Contagem do quadro' });
    expect(within(strip).getAllByRole('button').map((button) => button.textContent)).toEqual(['Bloqueadas1', 'Em validação1', 'Prontas para finalizar1', 'Aguardando conferência0', 'Em execução2', 'Na fila0']);
  });

  it('rola até a raia ao clicar na contagem', () => {
    const scrollIntoView = vi.fn();
    Element.prototype.scrollIntoView = scrollIntoView;
    const { container } = render(<Board tasks={every} />);
    fireEvent.click(within(screen.getByRole('navigation', { name: 'Contagem do quadro' })).getByRole('button', { name: 'Em execução2' }));
    expect(scrollIntoView).toHaveBeenCalledWith({ block: 'start', behavior: 'smooth' });
    expect(scrollIntoView.mock.contexts[0]).toBe(container.querySelector('section[data-column="running"]'));
  });

  it('conta e rola por grupo no agrupamento por onda', () => {
    const scrollIntoView = vi.fn();
    Element.prototype.scrollIntoView = scrollIntoView;
    const waved = [t('TASK-01', 'pending', { wave: '1' }), t('TASK-02', 'pending', { wave: '1' }), t('TASK-03', 'pending', { wave: '2' })];
    const { container } = render(<Board tasks={waved} group="onda" />);
    const strip = within(screen.getByRole('navigation', { name: 'Contagem do quadro' }));
    expect(strip.getAllByRole('button').map((button) => button.textContent)).toEqual(['Onda 12', 'Onda 21']);
    fireEvent.click(strip.getByRole('button', { name: 'Onda 21' }));
    expect(scrollIntoView.mock.contexts[0]).toBe(container.querySelector('section[data-group="2"]'));
    expect(screen.queryByRole('button', { name: /^Etapas:/ })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Ordem do fluxo' })).toBeNull();
  });
});

describe('Visualização em blocos', () => {
  beforeEach(() => localStorage.clear());
  const t = (id: string, status: string, over: object = {}) => ({ ...task(id, status, over), spec: 'SPEC-001' });
  const every = [t('TASK-01', 'pending'), t('TASK-02', 'approved'), t('TASK-03', 'in_progress'), t('TASK-04', 'in_progress'), t('TASK-05', 'executed'), t('TASK-06', 'validating'), t('TASK-07', 'blocked'), t('TASK-08', 'done')];
  const ids = (root: Element | Document, selector: string) => Array.from(root.querySelectorAll(selector)).map((item) => item.getAttribute('data-column'));
  const allColumns = BOARD_SECTIONS.map((section) => section.id);

  it('agrupa as raias em Agora, A seguir e Concluídas na ordem do fluxo', () => {
    localStorage.setItem('vostok.quadro.raias', JSON.stringify(allColumns));
    const { container } = render(<Board tasks={every} view="blocos" />);
    expect(ids(container, 'section[data-column]')).toEqual(['queued', 'running', 'awaiting_review', 'executed', 'validating', 'blocked', 'pending', 'approved', 'ready', 'done', 'cancelled']);
    const titles = Array.from(container.querySelectorAll('section[data-block] > header h2')).map((title) => title.textContent);
    expect(titles).toEqual(['Agora', 'A seguir']);
    expect(ids(screen.getByRole('region', { name: 'Agora' }), 'section[data-column]')).toEqual(['queued', 'running', 'awaiting_review', 'executed', 'validating', 'blocked']);
    expect(ids(screen.getByRole('region', { name: 'A seguir' }), 'section[data-column]')).toEqual(['pending', 'approved', 'ready']);
  });

  it('mostra a contagem de cada bloco e a faixa na ordem dos blocos', () => {
    localStorage.setItem('vostok.quadro.raias', JSON.stringify(allColumns));
    render(<Board tasks={every} view="blocos" />);
    expect(screen.getByRole('region', { name: /^Agora/ }).querySelector('header')?.textContent).toBe('Agora5');
    expect(screen.getByRole('region', { name: /^A seguir/ }).querySelector('header')?.textContent).toBe('A seguir2');
    const strip = within(screen.getByRole('navigation', { name: 'Contagem do quadro' })).getAllByRole('button').map((button) => button.textContent);
    expect(strip).toEqual(['Na fila0', 'Em execução2', 'Aguardando conferência0', 'Prontas para finalizar1', 'Em validação1', 'Bloqueadas1', 'Para aprovar1', 'Aprovadas0', 'Prontas para execução1', 'Concluídas1', 'Canceladas0']);
  });

  it('aplica o filtro de etapas e esconde o bloco sem raia visível', () => {
    const { container } = render(<Board tasks={every} view="blocos" />);
    expect(screen.getByRole('region', { name: /^Agora/ })).toBeTruthy();
    expect(screen.queryByRole('region', { name: /^A seguir/ })).toBeNull();
    expect(container.querySelector('section[data-column="done"]')).toBeNull();
    expect(ids(container, 'section[data-column]')).toEqual(['queued', 'running', 'awaiting_review', 'executed', 'validating', 'blocked']);
    expect(screen.queryByRole('button', { name: 'Ordem do fluxo' })).toBeNull();
  });

  it('mostra o quadro vazio sem nenhuma raia', () => {
    localStorage.setItem('vostok.quadro.raias', '[]');
    const { container } = render(<Board tasks={every} view="blocos" />);
    expect(screen.getByText('Nenhuma raia selecionada')).toBeTruthy();
    expect(container.querySelector('section[data-block]')).toBeNull();
  });
});

describe('TasksPage com o seletor de visualização', () => {
  const overview = { project: 'p', archived: [], specs: [
    { meta: meta('SPEC-001'), plan: false, plan_outdated: false, tasks: [task('TASK-01', 'pending', { wave: '1', persona: 'dev' }), task('TASK-02', 'pending', { wave: '2', persona: 'dev' }), task('TASK-03', 'pending', { wave: '2', persona: 'qa' })] },
  ] };
  const open = async () => { mockFetch(() => json(overview)); render(<TasksPage version={0} />); await screen.findByRole('group', { name: 'Visualização' }); };
  const switcher = () => within(screen.getByRole('group', { name: 'Visualização' }));
  const pressed = (name: string) => switcher().getByRole('button', { name }).getAttribute('aria-pressed');

  it('troca para blocos, esconde o Agrupar por e lembra a escolha ao recarregar', async () => {
    await open();
    expect(pressed('Lista')).toBe('true');
    fireEvent.click(switcher().getByRole('button', { name: 'Blocos' }));
    expect(pressed('Blocos')).toBe('true');
    expect(localStorage.getItem('vostok.quadro.visualizacao')).toBe('blocos');
    expect(screen.getByRole('region', { name: /^A seguir/ })).toBeTruthy();
    expect(screen.queryByRole('combobox', { name: 'Agrupar por' })).toBeNull();
    cleanup();
    await open();
    expect(pressed('Blocos')).toBe('true');
    expect(screen.getByRole('region', { name: /^A seguir/ })).toBeTruthy();
  });

  it('volta à lista com uma visualização salva que não existe', async () => {
    localStorage.setItem('vostok.quadro.visualizacao', 'quadro');
    await open();
    expect(pressed('Lista')).toBe('true');
    expect(screen.getByRole('combobox', { name: 'Agrupar por' })).toBeTruthy();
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
    fireEvent.change(screen.getByRole('combobox', { name: 'Persona' }), { target: { value: 'qa' } });
    expect(screen.getByText('Título TASK-03')).toBeTruthy();
    expect(screen.queryByText('Título TASK-01')).toBeNull();
  });
});
