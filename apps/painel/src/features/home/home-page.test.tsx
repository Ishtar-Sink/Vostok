import axe from 'axe-core';
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { OpenSpec, TaskSummary } from '../../shared/api';
import { blockOf } from '../../theme/css-blocks';
import css from './home-page.module.css?raw';
import { HomePage } from './home-page';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
const overview = (specs: OpenSpec[]) => ({ project: 'proj', specs, archived: [] });

const task = (id: string, status: string, over: Partial<TaskSummary> = {}): TaskSummary => ({
  id,
  title: `Título ${id}`,
  status,
  wave: '1',
  profile: 'padrao',
  persona: '',
  model: '',
  depends_on: '',
  covers: '',
  type: 'tarefa',
  description: '',
  ...over,
});

const spec = (id: string, status: string, over: Partial<OpenSpec> = {}): OpenSpec => ({
  meta: { id, title: `Spec ${id}`, status, type: 'feature', author: '', created_at: '', updated_at: '', refined_at: '', approved_at: '', adjustments: '' },
  plan: false,
  plan_outdated: false,
  tasks: [],
  ...over,
});

const COM_PENDENCIAS = [
  spec('SPEC-001', 'refined'),
  spec('SPEC-002', 'approved', { plan: true, tasks: [task('TASK-01', 'pending')] }),
  spec('SPEC-003', 'planned', {
    tasks: [
      task('TASK-01', 'awaiting_review', { pending_reviews: 2 }),
      task('TASK-02', 'blocked', { waiting_reason: 'aguarda a TASK-01', status_since: '2026-12-05T12:00:00' }),
      task('TASK-03', 'in_progress'),
    ],
  }),
];

const MUITAS = Array.from({ length: 7 }, (_, index) => spec(`SPEC-00${String(index + 1)}`, 'refined'));

const tasksOf = (prefix: number, status: string, count: number, over: Partial<TaskSummary> = {}) =>
  Array.from({ length: count }, (_, index) => task(`TASK-${String(prefix + index).padStart(2, '0')}`, status, over));

// 1 bloqueio, 3 tarefas a conferir (10 evidências), 12 linhas de aprovação de todos os tipos, que somam 14 aprovações, e 2 specs em execução.
const DOZE = [
  spec('SPEC-001', 'refined'),
  spec('SPEC-002', 'refined'),
  spec('SPEC-003', 'approved', { plan: true }),
  spec('SPEC-004', 'planned', {
    tasks: [
      task('TASK-01', 'blocked'),
      task('TASK-02', 'awaiting_review', { pending_reviews: 2 }),
      task('TASK-03', 'awaiting_review', { pending_reviews: 3 }),
      task('TASK-04', 'awaiting_review', { pending_reviews: 5 }),
    ],
  }),
  spec('SPEC-005', 'implemented'),
  spec('SPEC-006', 'planned', { tasks: [task('TASK-01', 'in_progress')] }),
  spec('SPEC-007', 'planned', { tasks: [task('TASK-01', 'in_progress')] }),
  ...[10, 11, 12].map((number) => spec(`SPEC-0${String(number)}`, 'planned', { tasks: [task('TASK-01', 'executed')] })),
  spec('SPEC-020', 'planned', { tasks: tasksOf(1, 'pending', 3) }),
  ...[21, 22, 23, 24].map((number) => spec(`SPEC-0${String(number)}`, 'planned', { tasks: [task('TASK-01', 'pending')] })),
];

const DEZ = Array.from({ length: 10 }, (_, index) => spec(`SPEC-${String(index + 1).padStart(3, '0')}`, 'refined'));

const stubOverview = (specs: OpenSpec[]) =>
  vi.stubGlobal(
    'fetch',
    vi.fn((url: string) => Promise.resolve(json(url === '/api/perguntas' ? { escopos: [] } : overview(specs)))),
  );

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date('2026-12-10T12:00:00'));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  history.replaceState(null, '', '/');
});

const groupHeadings = () => screen.getAllByRole('heading', { level: 2 }).map((item) => item.textContent);
const summary = () => Array.from(document.querySelectorAll('p')).find((item) => /^\d+ pendências?:/.test(item.textContent));
const linksOf = (name: RegExp) => within(screen.getByRole('region', { name })).getAllByRole('link');
const follows = (before: Node, after: Node) => Boolean(before.compareDocumentPosition(after) & Node.DOCUMENT_POSITION_FOLLOWING);

describe('HomePage', () => {
  it('o cabeçalho mostra a data e o título Início', async () => {
    stubOverview(COM_PENDENCIAS);
    render(<HomePage version={0} />);
    expect(await screen.findByRole('heading', { level: 1, name: 'Início' })).toBeTruthy();
    expect(screen.getByText('Quinta-feira, 10 de dezembro')).toBeTruthy();
    expect(screen.queryByText('Só o que precisa de você agora, na ordem da CLI.')).toBeNull();
  });

  it('a frase de resumo conta as pendências', async () => {
    stubOverview(COM_PENDENCIAS);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    expect(summary()?.textContent).toBe('5 pendências: 1 bloqueio, 1 conferência (2 evidências), 3 aprovações.');
    cleanup();
    stubOverview([spec('SPEC-001', 'refined')]);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    expect(summary()?.textContent).toBe('1 pendência: 1 aprovação.');
  });

  it('a ordem é resumo, Bloqueios e conferências, Aprovações e Em execução', async () => {
    stubOverview(COM_PENDENCIAS);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    const headings = groupHeadings();
    expect(headings).toHaveLength(3);
    expect(headings[0]).toMatch(/^Bloqueios e conferências/);
    expect(headings[1]).toMatch(/^Aprovações/);
    expect(headings[2]).toMatch(/^Em execução/);
    const paragraph = summary();
    expect(paragraph).toBeTruthy();
    expect(follows(paragraph as Node, screen.getAllByRole('heading', { level: 2 })[0])).toBe(true);
  });

  it('Bloqueios e conferências lista as bloqueadas antes das conferências', async () => {
    stubOverview(COM_PENDENCIAS);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    const links = linksOf(/^Bloqueios e conferências/);
    expect(links).toHaveLength(2);
    expect(links[0].textContent).toMatch(/Destravar.*aguarda a TASK-01/);
    expect(links[1].textContent).toMatch(/Conferir.*2 evidências/);
    expect(links[1].getAttribute('href')).toBe('/conferir?spec=SPEC-003&tarefa=TASK-01');
    fireEvent.click(links[1]);
    expect(window.location.pathname + window.location.search).toBe('/conferir?spec=SPEC-003&tarefa=TASK-01');
  });

  it('Aprovações lista todas as aprovações, sem Ver tudo', async () => {
    stubOverview(MUITAS);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    expect(linksOf(/^Aprovações/)).toHaveLength(7);
    expect(screen.queryByRole('button', { name: /Ver tudo/ })).toBeNull();
  });

  it('com 12 linhas de 14 aprovações mostra as 10 primeiras na ordem e Ver todas (14)', async () => {
    stubOverview(DOZE);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    const region = screen.getByRole('region', { name: /^Aprovações/ });
    const more = within(region).getByRole('link', { name: 'Ver todas (14)' });
    expect(more.getAttribute('href')).toBe('/trabalho?pendencia=1');
    const rows = within(region).getAllByRole('link').filter((link) => link !== more);
    expect(rows.map((link) => link.querySelector('b')?.textContent)).toEqual([
      'Finalizar spec',
      'Finalizar tarefas',
      'Finalizar tarefas',
      'Finalizar tarefas',
      'Aprovar plano',
      'Aprovar spec',
      'Aprovar spec',
      'Aprovar tarefas',
      'Aprovar tarefas',
      'Aprovar tarefas',
    ]);
    expect(rows[7].textContent).toContain('3 tarefas');
    expect(follows(rows[9], more)).toBe(true);
    expect(within(region).getByRole('heading', { level: 2 }).textContent).toBe('Aprovações14');
    expect(summary()?.textContent).toBe('18 pendências: 1 bloqueio, 3 conferências (10 evidências), 14 aprovações.');
    expect(linksOf(/^Em execução/)).toHaveLength(2);
  });

  it('com 10 aprovações mostra as 10, sem Ver todas', async () => {
    stubOverview(DEZ);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    expect(linksOf(/^Aprovações/)).toHaveLength(10);
    expect(screen.queryByRole('link', { name: /Ver todas/ })).toBeNull();
  });

  it('a tarefa sem evidência a conferir fica em Em execução e não conta como pendência', async () => {
    stubOverview([spec('SPEC-001', 'refined'), spec('SPEC-003', 'planned', { tasks: [task('TASK-01', 'awaiting_review', { pending_reviews: 0 })] })]);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    expect(summary()?.textContent).toBe('1 pendência: 1 aprovação.');
    expect(screen.queryByRole('heading', { name: /^Bloqueios e conferências/ })).toBeNull();
    expect(screen.queryByText(/Conferir/)).toBeNull();
    const links = linksOf(/^Em execução/);
    expect(links).toHaveLength(1);
    expect(links[0].textContent).toMatch(/Aguarda o agente/);
    expect(links[0].textContent).toMatch(/1 tarefa/);
    expect(links[0].getAttribute('href')).toBe('/specs/SPEC-003');
  });

  it('Em execução lista uma linha por spec, sem botão', async () => {
    stubOverview(COM_PENDENCIAS);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    const links = linksOf(/^Em execução/);
    expect(links.map((link) => link.getAttribute('href'))).toEqual(['/specs/SPEC-003']);
    expect(within(screen.getByRole('region', { name: /^Em execução/ })).queryByRole('button')).toBeNull();
    expect(links[0].textContent).toMatch(/1 tarefa/);
  });

  it('o cabeçalho de Bloqueios e conferências tem Conferir tudo com o total de evidências', async () => {
    stubOverview(COM_PENDENCIAS);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    const button = within(screen.getByRole('region', { name: /^Bloqueios e conferências/ })).getByRole('button', { name: 'Conferir tudo (2)' });
    await userEvent.click(button);
    expect(window.location.pathname).toBe('/conferir');
    window.history.replaceState(null, '', '/');
    cleanup();
    stubOverview([spec('SPEC-001', 'refined')]);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    expect(screen.queryByRole('button', { name: /Conferir tudo/ })).toBeNull();
  });

  it('tarefas da mesma spec com a mesma ação viram uma linha da spec', async () => {
    stubOverview([spec('SPEC-060', 'planned', { tasks: [task('TASK-01', 'pending'), task('TASK-02', 'pending')] })]);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    const links = linksOf(/^Aprovações/);
    expect(links).toHaveLength(1);
    expect(links[0].getAttribute('href')).toBe('/specs/SPEC-060');
    for (const text of ['Aprovar tarefas', 'SPEC-060', '2 tarefas']) expect(links[0].textContent).toContain(text);
    expect(links[0].textContent).not.toContain('TASK-01');
  });

  it('o grupo sem itens não aparece, nem o Em execução', async () => {
    stubOverview([spec('SPEC-001', 'refined')]);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    expect(screen.queryByRole('heading', { name: /^Bloqueios e conferências/ })).toBeNull();
    expect(screen.getByRole('heading', { level: 2, name: /^Aprovações/ })).toBeTruthy();
    expect(screen.queryByRole('heading', { name: /^Em execução/ })).toBeNull();
  });

  it('sem pendências mostra Sem pendências e o grupo Em execução logo abaixo', async () => {
    stubOverview([spec('SPEC-003', 'planned', { tasks: [task('TASK-03', 'in_progress')] })]);
    render(<HomePage version={0} />);
    const empty = await screen.findByText('Sem pendências');
    expect(screen.getByText('Bloqueios, conferências e aprovações aparecem aqui.')).toBeTruthy();
    expect(groupHeadings()).toHaveLength(1);
    const running = screen.getByRole('heading', { level: 2, name: /^Em execução/ });
    expect(follows(empty, running)).toBe(true);
    expect(summary()).toBeUndefined();
    cleanup();
    stubOverview([]);
    render(<HomePage version={0} />);
    expect(await screen.findByText('Sem pendências')).toBeTruthy();
    expect(screen.queryByRole('heading', { name: /^Em execução/ })).toBeNull();
    expect(screen.queryByText('Nenhuma tarefa em execução.')).toBeNull();
  });

  it('mostra o erro quando a API falha', async () => {
    vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response('', { status: 500 }))));
    render(<HomePage version={0} />);
    expect(await screen.findByText('Não foi possível ler o harness')).toBeTruthy();
  });

  it('mostra a carga primeiro', () => {
    vi.stubGlobal('fetch', vi.fn(() => new Promise(() => {})));
    render(<HomePage version={0} />);
    expect(screen.getByText('Carregando as pendências')).toBeTruthy();
  });

  it('sem violação de axe', async () => {
    for (const specs of [COM_PENDENCIAS, []]) {
      stubOverview(specs);
      const { container } = render(
        <main>
          <HomePage version={0} />
        </main>,
      );
      await screen.findByRole('heading', { level: 1 });
      const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
      expect(result.violations).toEqual([]);
      cleanup();
    }
  });

  it('a linha tem os cinco campos na ordem', async () => {
    stubOverview(COM_PENDENCIAS);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    const [row] = linksOf(/^Bloqueios e conferências/);
    expect(Array.from(row.children).map((child) => child.tagName.toLowerCase())).toEqual(['span', 'span', 'span', 'span', 'span']);
    expect(row.children[1].textContent).toBe('Destravar');
    expect(row.children[2].textContent).toContain('SPEC-003 · TASK-02');
    expect(row.children[2].textContent).toContain('aguarda a TASK-01');
    expect(row.children[3].textContent).toBe('há 5 dias');
    expect(row.children[4].textContent).toBe('Abrir');
  });

  it('a conferência traz as evidências na coluna da quantidade', async () => {
    stubOverview(COM_PENDENCIAS);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    const [, review] = linksOf(/^Bloqueios e conferências/);
    expect(review.children[3].textContent).toBe('2 evidências');
  });

  it('a linha sem registro da entrada aparece sem a idade', async () => {
    stubOverview([spec('SPEC-001', 'planned', { tasks: [task('TASK-01', 'blocked')] })]);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1 });
    const [row] = linksOf(/^Bloqueios e conferências/);
    expect(row.children[3].textContent).toBe('');
  });
});

describe('linha do Início (CSS)', () => {
  it('as linhas dividem as colunas da lista (subgrid), então o item começa depois da ação mais longa', () => {
    expect(blockOf(css, '.rows')['grid-template-columns']).toBe('auto auto minmax(0, 1fr) auto auto');
    expect(blockOf(css, '.line')['grid-template-columns']).toBe('subgrid');
    expect(blockOf(css, '.rows .row')['grid-template-columns']).toBe('subgrid');
  });

  it('o texto é centralizado pelo desenho das letras', () => {
    for (const selector of ['.action', '.amount']) {
      expect(blockOf(css, selector)['text-box']).toBe('trim-both cap alphabetic');
    }
  });

  it('o título não apara o texto, para o corte do overflow não comer as descendentes', () => {
    expect(blockOf(css, '.title')['overflow']).toBe('hidden');
    expect(blockOf(css, '.title')['text-box']).toBeUndefined();
  });

  it('a quantidade e a idade ficam numa coluna à direita', () => {
    expect(blockOf(css, '.amount')['justify-self']).toBe('end');
    expect(blockOf(css, '.amount')['text-align']).toBe('end');
  });

  it('o título e o motivo do bloqueio são cortados com reticências numa linha', () => {
    expect(blockOf(css, '.title')['text-overflow']).toBe('ellipsis');
    expect(blockOf(css, '.title')['white-space']).toBe('nowrap');
    expect(blockOf(css, '.why')['text-overflow']).toBe('ellipsis');
  });
});
