import { cleanup, fireEvent, render, screen, within } from '@testing-library/preact';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import cardStyles from '../../ui/card/card.module.css';
import { SpecPage } from './spec-page';

const task = (id: string, status: string, over: object = {}) => ({ id, title: `Título ${id}`, status, wave: '1', profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', ...over });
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
afterEach(() => { cleanup(); vi.unstubAllGlobals(); history.replaceState(null, '', '/'); });

const detail = (path: string, status = 'planned') => ({
  meta: meta('SPEC-001', status),
  path,
  plan: true,
  markdown: '# Título\n\n## Objetivo\nTexto.\n\n## Escopo\nMais texto.\n',
  tasks: [task('TASK-01', 'done'), task('TASK-02', 'pending')],
});
const route = (path: string, body: unknown) => (url: string) => (url.startsWith(path) ? json(body) : new Response('', { status: 404 }));

describe('SpecPage', () => {
  it('mostra as abas, os metadados e as tarefas', async () => {
    mockFetch(route('/api/specs/', detail('vostok/work/specs/approved/SPEC-001.md')));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    expect(await screen.findByRole('tablist', { name: 'Partes da spec' })).toBeTruthy();
    expect(screen.getByText('1 de 2 concluídas')).toBeTruthy();
    expect(screen.getByRole('link', { name: /TASK-02/ }).getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-02');
  });

  it('não oferece editar o arquivo', async () => {
    mockFetch(route('/api/specs/', detail('vostok/work/specs/refined/SPEC-001.md', 'refined')));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    expect(screen.queryByRole('button', { name: /Editar/ })).toBeNull();
  });

  it('aponta o quadro para o menu Tarefas, sem a visão Quadro', async () => {
    mockFetch(route('/api/specs/', detail('vostok/work/specs/approved/SPEC-001.md')));
    const { container } = render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Ver o quadro' }));
    expect(location.pathname + location.search).toBe('/tarefas?spec=SPEC-001');
    const link = within(screen.getByRole('navigation', { name: 'Visões da spec' })).getByRole('link', { name: 'Quadro (2)' });
    expect(link.getAttribute('href')).toBe('/tarefas?spec=SPEC-001');
    expect(link.getAttribute('aria-current')).toBeNull();
    expect(container.querySelector('section[data-column]')).toBeNull();
  });

  it('shows the plan view and its empty state when there is no plan', async () => {
    mockFetch((url) => (url.startsWith('/api/planos') ? json({ id: 'SPEC-001', path: 'p.md', markdown: '## Plano\nx' }) : json(detail('vostok/work/specs/approved/SPEC-001.md'))));
    render(<SpecPage id="SPEC-001" view="plano" version={0} />);
    expect(await screen.findByText('Revisão')).toBeTruthy();
    expect(screen.queryByRole('tablist')).toBeNull();
    expect(screen.queryByRole('navigation', { name: 'Nesta página' })).toBeNull();
  });

  it('shows the plan error state', async () => {
    mockFetch((url) => (url.startsWith('/api/planos') ? new Response('', { status: 404 }) : json(detail('vostok/work/specs/approved/SPEC-001.md'))));
    render(<SpecPage id="SPEC-001" view="plano" version={0} />);
    expect(await screen.findByText('Nenhum plano aberto')).toBeTruthy();
  });

  it('shows the error state when the spec cannot be read', async () => {
    mockFetch(() => new Response('', { status: 404 }));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    expect(await screen.findByText('Não foi possível abrir SPEC-001')).toBeTruthy();
  });

  const outdatedBody = { ...detail('vostok/work/specs/approved/SPEC-001.md', 'approved'), plan: true, plan_outdated: true, tasks: [] };

  it('mostra o aviso de plano desatualizado na spec', async () => {
    mockFetch(route('/api/specs/', outdatedBody));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    expect(await screen.findByText('Plano desatualizado')).toBeTruthy();
    expect(screen.getByText('Desatualizado: a spec mudou depois do plano.')).toBeTruthy();
  });

  it('mostra o aviso de plano desatualizado na visão do plano', async () => {
    mockFetch((url) => (url.startsWith('/api/planos') ? json({ id: 'SPEC-001', path: 'p.md', markdown: '## Plano\nx' }) : json(outdatedBody)));
    render(<SpecPage id="SPEC-001" view="plano" version={0} />);
    expect(await screen.findByText(/A spec mudou depois deste plano/)).toBeTruthy();
    expect(screen.queryByText('Revisão')).toBeNull();
  });

  it('não mostra botão de ação em nenhum status', async () => {
    for (const status of ['draft', 'refined', 'approved', 'planned']) {
      for (const withPlan of [true, false]) {
        const body = { ...detail(`vostok/work/specs/${status}/SPEC-001.md`, status), plan: withPlan };
        mockFetch(route('/api/specs/', body));
        const { unmount } = render(<SpecPage id="SPEC-001" view="documento" version={0} />);
        await screen.findByRole('tablist', { name: 'Partes da spec' });
        for (const button of screen.queryAllByRole('button')) expect(button.textContent ?? '').not.toMatch(/Aprovar|Refinar|Planejar|Ajustar|Refazer|Executar|Finalizar|Editar/);
        unmount();
      }
    }
  });
});

const feature = ['# T', '## Objetivo', 'texto-objetivo', '## Requisitos funcionais', 'texto-requisitos', '## Casos de teste', 'texto-testes', '## Registro de decisões', 'texto-decisoes', '## Seção nova', 'texto-nova'].join('\n\n');
const study = ['# T', '## Objetivo', 'texto-objetivo', '## Perguntas da investigação', 'texto-perguntas', '## Critérios de aceite', 'texto-criterios', '## Referências', 'texto-ref'].join('\n\n');
const withMarkdown = (markdown: string) => ({ ...detail('vostok/work/specs/approved/SPEC-001.md'), markdown });
const tabNames = () => screen.getAllByRole('tab').map((tab) => tab.textContent);

describe('SpecPage em abas', () => {
  it('mostra as quatro abas na spec de recurso, com a seção não prevista em Visão geral', async () => {
    mockFetch(route('/api/specs/', withMarkdown(feature)));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    expect(tabNames()).toEqual(['Visão geral', 'Requisitos', 'Testes e aceite', 'Decisões']);
    expect(screen.getByRole('tab', { name: 'Visão geral' }).getAttribute('aria-selected')).toBe('true');
    expect(screen.getByText('texto-nova')).toBeTruthy();
    fireEvent.click(screen.getByRole('tab', { name: 'Requisitos' }));
    expect(screen.getByText('texto-requisitos')).toBeTruthy();
    expect(screen.queryByText('texto-objetivo')).toBeNull();
  });

  it('mostra só as abas com seção na spec de estudo', async () => {
    mockFetch(route('/api/specs/', withMarkdown(study)));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    expect(tabNames()).toEqual(['Visão geral', 'Testes e aceite', 'Decisões']);
    expect(screen.getByText('texto-perguntas')).toBeTruthy();
  });

  it('abre a aba do hash e guarda a aba aberta no hash', async () => {
    history.replaceState(null, '', '/specs/SPEC-001#testes');
    mockFetch(route('/api/specs/', withMarkdown(feature)));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    expect(screen.getByRole('tab', { name: 'Testes e aceite' }).getAttribute('aria-selected')).toBe('true');
    fireEvent.click(screen.getByRole('tab', { name: 'Decisões' }));
    expect(window.location.hash).toBe('#decisoes');
  });

  it('abre a primeira aba com hash desconhecido', async () => {
    history.replaceState(null, '', '/specs/SPEC-001#nada');
    mockFetch(route('/api/specs/', withMarkdown(feature)));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    expect(screen.getByRole('tab', { name: 'Visão geral' }).getAttribute('aria-selected')).toBe('true');
  });

  it('não mostra o índice nem o card do conteúdo e mantém o aside', async () => {
    mockFetch(route('/api/specs/', withMarkdown(feature)));
    const { container } = render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    expect(screen.queryByRole('navigation', { name: 'Nesta página' })).toBeNull();
    expect(container.querySelector('.' + cardStyles.root)).toBeNull();
    const aside = within(screen.getByRole('complementary'));
    for (const label of ['Status', 'Tipo', 'Autor', 'Criada', 'Aprovada', 'Ajustes']) expect(aside.getByText(label)).toBeTruthy();
    expect(aside.getByText('1 de 2 concluídas')).toBeTruthy();
  });
});

describe('condução autônoma', () => {
  const autonomy = { desde: 'planned', ate: 'implemented', motivo: 'conduz até a implementação', data: '2026-12-01T12:00:00Z', regra: 'abc123', revogado: '' };
  const decisions = [
    { number: '1', date: '2026-12-01T12:10:00Z', stage: 'approve-task', decision: 'Aprovou a TASK-01', checks: 'C1,C2,C3,C4,C5,C6', source: 'RF-08' },
    { number: '2', date: '2026-12-01T12:40:00Z', stage: 'execute-task', decision: 'Executou a TASK-01', checks: 'C1,C2,C3,C4,C5,C6', source: '"pode seguir"' },
  ];
  const under = (status: string) => ({ ...detail('vostok/work/specs/refined/SPEC-001.md', status), autonomy, decisions });

  it('mostra o selo no cabeçalho da spec sob o aval', async () => {
    mockFetch(route('/api/specs/', under('planned')));
    const { container } = render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    const header = container.querySelector('header') as HTMLElement;
    expect(within(header).getByText('Condução autônoma')).toBeTruthy();
  });

  it('sem o aval não mostra o selo nem a seção', async () => {
    mockFetch(route('/api/specs/', detail('vostok/work/specs/refined/SPEC-001.md')));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    expect(screen.queryByText('Condução autônoma')).toBeNull();
  });

  it('com o aval encerrado o cabeçalho não mostra o selo e a lateral mostra encerrada', async () => {
    mockFetch(route('/api/specs/', under('implemented')));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    expect(screen.getAllByText('Condução autônoma')).toHaveLength(1);
    expect(within(screen.getByRole('complementary')).getByText('Encerrada')).toBeTruthy();
  });

  it('mostra as decisões na lateral do documento', async () => {
    mockFetch(route('/api/specs/', under('planned')));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    const list = within(screen.getByRole('complementary')).getByRole('list', { name: 'Decisões registradas' });
    expect(within(list).getAllByRole('listitem')).toHaveLength(2);
    expect(within(list).getByText('Fonte: RF-08')).toBeTruthy();
    expect(within(list).getByText('Fonte: "pode seguir"')).toBeTruthy();
  });
});

describe('voltas', () => {
  const loop = (over: object = {}) => ({ number: 1, date: '2026-12-01T10:00:00Z', signal: 'ajustes-tarefa', target: 'TASK-01', task: 'TASK-01', signature: '3f2a9c1b7d4e', count: 5, limit: 4, brake: false, ...over });
  const base = () => detail('vostok/work/specs/refined/SPEC-001.md');

  it('mostra o selo no cabeçalho e a lista de voltas na lateral', async () => {
    const loops = [loop(), loop({ number: 2, date: '2026-12-02T11:30:00Z', signal: 'validacao-recusada', target: 'SPEC-001', task: null, count: 4, limit: 3 })];
    mockFetch(route('/api/specs/', { ...base(), loops }));
    const { container } = render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    expect(within(container.querySelector('header') as HTMLElement).getByText('2 voltas')).toBeTruthy();
    const list = within(screen.getByRole('complementary')).getByRole('list', { name: 'Voltas registradas' });
    const items = within(list).getAllByRole('listitem');
    expect(items).toHaveLength(2);
    expect(within(items[0]).getByText('ajustes-tarefa')).toBeTruthy();
    expect(within(items[0]).getByText('5 de 4')).toBeTruthy();
    expect(within(items[0]).getByText('#1 · 01/12/2026')).toBeTruthy();
    expect(within(items[0]).getByRole('link', { name: 'TASK-01' }).getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-01');
    expect(within(items[1]).getByText('SPEC-001')).toBeTruthy();
    expect(within(items[1]).queryByRole('link')).toBeNull();
  });

  it('com freio o selo avisa o freio e a volta mostra o freio', async () => {
    mockFetch(route('/api/specs/', { ...base(), loops: [loop({ count: 12, brake: true })] }));
    const { container } = render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    expect(within(container.querySelector('header') as HTMLElement).getByText('1 volta · freio')).toBeTruthy();
    const list = within(screen.getByRole('complementary')).getByRole('list', { name: 'Voltas registradas' });
    expect(within(within(list).getAllByRole('listitem')[0]).getByText('Freio')).toBeTruthy();
  });

  it('sem voltas não mostra o selo nem a seção', async () => {
    for (const body of [base(), { ...base(), loops: [] }]) {
      mockFetch(route('/api/specs/', body));
      render(<SpecPage id="SPEC-001" view="documento" version={0} />);
      await screen.findByRole('tablist', { name: 'Partes da spec' });
      expect(screen.queryByText(/\d+ voltas?/)).toBeNull();
      expect(screen.queryByText('Voltas detectadas')).toBeNull();
      expect(screen.queryByRole('list', { name: 'Voltas registradas' })).toBeNull();
      cleanup();
    }
  });
});

describe('cancelamento', () => {
  const posts = (fn: ReturnType<typeof mockFetch>) => fn.mock.calls.filter(([, init]) => init?.method === 'POST');
  const gets = (fn: ReturnType<typeof mockFetch>) => fn.mock.calls.filter(([url, init]) => url === '/api/specs/SPEC-001' && init?.method !== 'POST');

  async function openDialog() {
    fireEvent.click(await screen.findByRole('button', { name: 'Cancelar a spec' }));
    return screen.getByRole('dialog', { name: 'Cancelar a SPEC-001' });
  }

  it('oferece cancelar só de rascunho a planejada', async () => {
    for (const status of ['draft', 'refined', 'approved', 'planned']) {
      mockFetch(route('/api/specs/', detail('p.md', status)));
      const { unmount } = render(<SpecPage id="SPEC-001" view="documento" version={0} />);
      expect(await screen.findByRole('button', { name: 'Cancelar a spec' })).toBeTruthy();
      unmount();
    }
    const others = [detail('p.md', 'implemented'), detail('p.md', 'archived'), detail('p.md', 'cancelled'), { ...detail('p.md', 'planned'), archived: true }];
    for (const body of others) {
      mockFetch(route('/api/specs/', body));
      const { unmount } = render(<SpecPage id="SPEC-001" view="documento" version={0} />);
      await screen.findByRole('tablist', { name: 'Partes da spec' });
      expect(screen.queryByRole('button', { name: 'Cancelar a spec' })).toBeNull();
      unmount();
    }
  });

  it('pede o motivo antes de cancelar', async () => {
    const fn = mockFetch(route('/api/specs/', detail('p.md', 'approved')));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    const dialog = await openDialog();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Confirmar o cancelamento' }));
    expect(within(dialog).getByText('Escreva o motivo.')).toBeTruthy();
    expect(posts(fn)).toHaveLength(0);
    fireEvent.keyDown(within(dialog).getByRole('textbox', { name: 'Motivo do cancelamento' }), { key: 'Escape' });
    expect(screen.queryByRole('dialog', { name: 'Cancelar a SPEC-001' })).toBeNull();
    expect(posts(fn)).toHaveLength(0);
  });

  it('cancela com o motivo e recarrega a spec', async () => {
    const fn = mockFetch((url, init) => (init?.method === 'POST' ? json({}) : route('/api/specs/', detail('p.md', 'approved'))(url)));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    const dialog = await openDialog();
    const before = gets(fn).length;
    fireEvent.input(within(dialog).getByRole('textbox', { name: 'Motivo do cancelamento' }), { target: { value: 'fora do roadmap' } });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Confirmar o cancelamento' }));
    await vi.waitFor(() => expect(gets(fn).length).toBeGreaterThan(before));
    const [url, init] = posts(fn)[0];
    expect(url).toBe('/api/specs/SPEC-001/cancelar');
    expect(init?.body).toBe('{"motivo":"fora do roadmap"}');
    await vi.waitFor(() => expect(screen.queryByRole('dialog', { name: 'Cancelar a SPEC-001' })).toBeNull());
  });

  it('mostra a recusa por tarefa em execução e orienta o rollback', async () => {
    const confirmSpy = vi.spyOn(window, 'confirm');
    const promptSpy = vi.spyOn(window, 'prompt');
    mockFetch((url, init) =>
      init?.method === 'POST'
        ? json({ erro: 'a spec tem tarefas em execução', tarefas: ['TASK-02'] }, 409)
        : route('/api/specs/', detail('p.md', 'planned'))(url),
    );
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    const dialog = await openDialog();
    fireEvent.input(within(dialog).getByRole('textbox', { name: 'Motivo do cancelamento' }), { target: { value: 'fora do roadmap' } });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Confirmar o cancelamento' }));
    expect(
      await within(dialog).findByText(
        'Não dá para cancelar: TASK-02 em execução. Peça ao agente, pelo chat, o rollback das tarefas da SPEC-001 e tente de novo.',
      ),
    ).toBeTruthy();
    expect(screen.getByRole('dialog', { name: 'Cancelar a SPEC-001' })).toBeTruthy();
    expect(confirmSpy).not.toHaveBeenCalled();
    expect(promptSpy).not.toHaveBeenCalled();
    confirmSpy.mockRestore();
    promptSpy.mockRestore();
  });

  it('mostra a data e o motivo da spec cancelada', async () => {
    const body = detail('p.md', 'cancelled');
    const cancelled = { ...body, meta: { ...body.meta, cancelled_at: '2026-12-06T18:00:00Z', cancel_reason: 'fora do roadmap' } };
    mockFetch(route('/api/specs/', cancelled));
    const { container } = render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    await screen.findByRole('tablist', { name: 'Partes da spec' });
    expect(within(container.querySelector('header') as HTMLElement).getByText('cancelada')).toBeTruthy();
    const aside = container.querySelector('aside') as HTMLElement;
    expect(within(aside).getByText('Cancelada')).toBeTruthy();
    expect(within(aside).getByText('Motivo')).toBeTruthy();
    expect(within(aside).getByText('fora do roadmap')).toBeTruthy();
  });

  it('conta as concluídas sem as canceladas', async () => {
    const body = { ...detail('vostok/work/specs/approved/SPEC-001.md'), tasks: [task('TASK-01', 'done'), task('TASK-02', 'cancelled'), task('TASK-03', 'pending')] };
    mockFetch(route('/api/specs/', body));
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    expect(await screen.findByText('1 de 2 concluídas')).toBeTruthy();
  });
});
