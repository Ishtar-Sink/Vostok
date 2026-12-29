import axe from 'axe-core';
import { act, cleanup, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { OpenSpec, TaskSummary } from '../../shared/api';
import { LATER_URL, type ConferenceQueue, type ConferenceTask } from '../../shared/review-queue-api';
import { HomePage } from './home-page';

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

const spec = (tasks: TaskSummary[]): OpenSpec => ({
  meta: { id: 'SPEC-001', title: 'Painel', status: 'planned', type: 'feature', author: '', created_at: '', updated_at: '', refined_at: '', approved_at: '', adjustments: '' },
  plan: false,
  plan_outdated: false,
  tasks,
});

const PENDING = [spec([task('TASK-01', 'awaiting_review', { pending_reviews: 1 }), task('TASK-02', 'in_progress')])];

const printed = (specId: string, id: string, prints = 1): ConferenceTask => ({
  spec: specId,
  spec_title: 'Painel',
  task: id,
  task_title: `Tela ${id}`,
  evidences: Array.from({ length: prints }, (_, index) => ({ id: `EV-0${index + 1}`, title: 'Tela', type: 'print' as const, notes: {}, hash: 'h1' })),
});

const queueOf = (...tasks: ConferenceTask[]): ConferenceQueue => ({ total: tasks.reduce((sum, item) => sum + item.evidences.length, 0), tasks });
const LIST = queueOf(printed('SPEC-001', 'TASK-03', 2), printed('QT-001', 'QT-001'));

type Later = ConferenceQueue | 'erro' | 'carregando';

function stubFetch(later: Later, specs: OpenSpec[] = PENDING) {
  const fetchMock = vi.fn((url: string) => {
    if (url === LATER_URL) {
      if (later === 'carregando') return new Promise<Response>(() => undefined);
      return Promise.resolve(later === 'erro' ? new Response('', { status: 500 }) : Response.json(later));
    }
    return Promise.resolve(Response.json(url === '/api/perguntas' ? { escopos: [] } : { project: 'proj', specs, archived: [] }));
  });
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  history.replaceState(null, '', '/');
});

const NAME = /^Para olhar depois/;
const group = () => screen.findByRole('region', { name: NAME });
const headings = () => screen.getAllByRole('heading', { level: 2 }).map((item) => item.textContent ?? '');
const summary = () => Array.from(document.querySelectorAll('p')).find((item) => /^\d+ pendências?:/.test(item.textContent ?? ''))?.textContent;

/** Espera a resposta da lista chegar à tela, para a ausência do grupo não passar antes da hora. */
async function applied(fetchMock: ReturnType<typeof stubFetch>) {
  const index = fetchMock.mock.calls.findIndex(([url]) => url === LATER_URL);
  const response = await fetchMock.mock.results[index].value;
  await waitFor(() => expect(response.bodyUsed).toBe(true));
  await act(() => new Promise((resolve) => setTimeout(resolve)));
}

async function renderWithoutGroup(later: Later) {
  const fetchMock = stubFetch(later);
  render(<HomePage version={0} />);
  await screen.findByRole('heading', { level: 1 });
  await waitFor(() => expect(fetchMock).toHaveBeenCalledWith(LATER_URL));
  if (later !== 'carregando') await applied(fetchMock);
  expect(screen.queryByRole('region', { name: NAME })).toBeNull();
  expect(screen.queryByRole('alert')).toBeNull();
}

describe('HomePage com prints para olhar depois', () => {
  it('o grupo Para olhar depois vem depois das pendências e antes de Em execução, com o selo', async () => {
    stubFetch(LIST);
    render(<HomePage version={0} />);
    const section = await group();
    expect(headings()).toEqual(['Bloqueios e conferências1', 'Para olhar depois3', 'Em execução1']);
    expect(within(section).getByText('Aprovada pela máquina')).toBeTruthy();
    expect(within(section).getByText('Não bloqueia nada')).toBeTruthy();
  });

  it('os prints da lista não entram na frase de pendências nem no Conferir tudo', async () => {
    stubFetch(LIST);
    render(<HomePage version={0} />);
    await group();
    expect(summary()).toBe('1 pendência: 1 conferência (1 evidência).');
    expect(screen.getByRole('button', { name: 'Conferir tudo (1)' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Olhar todos (3)' })).toBeTruthy();
  });

  it('cada linha leva à lista daquela tarefa, inclusive a avulsa sem repetir o ID', async () => {
    stubFetch(LIST);
    render(<HomePage version={0} />);
    const links = within(await group()).getAllByRole('link');
    expect(links.map((link) => link.getAttribute('href'))).toEqual([
      '/conferir?lista=depois&spec=SPEC-001&tarefa=TASK-03',
      '/conferir?lista=depois&spec=QT-001&tarefa=QT-001',
    ]);
    expect(links[0].textContent).toContain('SPEC-001 · TASK-03');
    expect(links[0].textContent).toContain('2 prints');
    expect(links[1].textContent).toContain('QT-001');
    expect(links[1].textContent).not.toContain('QT-001 · QT-001');
    expect(links[1].textContent).toContain('1 print');
    within(await group()).getByRole('button', { name: 'Olhar todos (3)' }).click();
    expect(window.location.search).toBe('?lista=depois');
  });

  it('com a lista vazia o grupo não aparece', async () => {
    await renderWithoutGroup(queueOf());
  });

  it('enquanto a lista carrega o grupo não aparece', async () => {
    await renderWithoutGroup('carregando');
  });

  it('o erro da lista mostra o aviso e deixa o resto do Início', async () => {
    stubFetch('erro');
    render(<HomePage version={0} />);
    expect(await screen.findByText('Não foi possível ler os prints para olhar depois')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Tentar de novo' })).toBeTruthy();
    expect(headings()).toEqual(['Bloqueios e conferências1', 'Em execução1']);
  });

  it('com mais de 10 tarefas mostra Ver todas com o total de prints', async () => {
    const many = Array.from({ length: 11 }, (_, index) => printed('SPEC-001', `TASK-${10 + index}`, 2));
    stubFetch(queueOf(...many));
    render(<HomePage version={0} />);
    const section = await group();
    const more = within(section).getByRole('link', { name: /Ver todas \(22\)/ });
    expect(more.getAttribute('href')).toBe('/conferir?lista=depois');
    expect(within(section).getAllByRole('listitem')).toHaveLength(10);
  });

  it('quando a lista muda o print aceito sai do grupo', async () => {
    stubFetch(LIST);
    const view = render(<HomePage version={0} />);
    expect(within(await group()).getAllByRole('listitem')).toHaveLength(2);
    stubFetch(queueOf(printed('QT-001', 'QT-001')));
    view.rerender(<HomePage version={1} />);
    await waitFor(() => expect(within(screen.getByRole('region', { name: NAME })).getAllByRole('listitem')).toHaveLength(1));
    expect(screen.getByRole('button', { name: 'Olhar todos (1)' })).toBeTruthy();
  });

  it('sem pendências o grupo aparece abaixo de Sem pendências', async () => {
    stubFetch(LIST, []);
    render(<HomePage version={0} />);
    const section = await group();
    const empty = screen.getByText('Sem pendências');
    expect(empty.compareDocumentPosition(section) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('o Início com a lista não tem violações no axe', async () => {
    stubFetch(LIST);
    const { container } = render(
      <main>
        <HomePage version={0} />
      </main>,
    );
    await group();
    const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(result.violations).toEqual([]);
  });
});
