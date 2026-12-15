import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { acceptEvidence, rejectEvidence, withdrawReview, type TaskDetail } from '../../shared/api';
import type { ConferenceQueue } from '../../shared/review-queue-api';
import { ConferencePage } from './conference-page';

vi.mock('../../shared/api', async (original) => ({
  ...(await original<typeof import('../../shared/api')>()),
  acceptEvidence: vi.fn(),
  rejectEvidence: vi.fn(),
  withdrawReview: vi.fn(),
}));

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});

beforeEach(() => {
  window.history.pushState(null, '', '/conferir');
  DETAILS = buildDetails();
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

const ev = (id: string, title: string) => ({ id, title, type: 'log' as const, notes: {}, hash: 'h1' });
const TASK_01 = { spec: 'SPEC-001', spec_title: 'Painel', task: 'TASK-01', task_title: 'Casca', evidences: [ev('EV-01', 'Log da casca'), ev('EV-02', 'Tela da casca')] };
const TASK_02 = { spec: 'SPEC-001', spec_title: 'Painel', task: 'TASK-02', task_title: 'Início', evidences: [ev('EV-01', 'Log do Início')] };
const QUEUE: ConferenceQueue = { total: 3, tasks: [TASK_01, TASK_02] };
const ONLY_TASK_02: ConferenceQueue = { total: 1, tasks: [TASK_02] };
const NO_ENTRY = { spec: null, task: null, evidence: null };

type Item = { id: string; name: string; title: string };

function detail(task: string, items: Item[]): TaskDetail {
  const notes = items.map((item) => `- \`${item.name}\` (automática): \`true\`\n  - Título: ${item.title}`).join('\n');
  return {
    spec: 'SPEC-001',
    state: { id: task, status: 'awaiting_review' },
    files: { verificacao: `### Evidências\n\n${notes}\n` },
    evidence: items.map((item) => ({ name: item.name, path: `x/${task}/${item.name}`, size: 100 })),
    reviews: items.map((item) => ({ id: item.id, name: item.name, kind: 'automática', status: 'a conferir', reason: '', sha256: 'h1' })),
  };
}

function buildDetails(): Record<string, TaskDetail> {
  return {
    '/api/tarefas/SPEC-001/TASK-01': detail('TASK-01', [
      { id: 'EV-01', name: 'log.txt', title: 'Log da casca' },
      { id: 'EV-02', name: 'tela.txt', title: 'Tela da casca' },
    ]),
    '/api/tarefas/SPEC-001/TASK-02': detail('TASK-02', [{ id: 'EV-01', name: 'log.txt', title: 'Log do Início' }]),
  };
}

let DETAILS = buildDetails();

function mockApi(queue: ConferenceQueue = QUEUE) {
  const fetchMock = vi.fn((url: string) => {
    if (url === '/api/conferencia') return Promise.resolve(Response.json(queue));
    if (url === '/api/visao') return Promise.resolve(Response.json({ project: 'Exemplo', specs: [], archived: [] }));
    if (DETAILS[url]) return Promise.resolve(Response.json(DETAILS[url]));
    return Promise.resolve(new Response('test a ... ok'));
  });
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

const popover = (name: string) => screen.getByRole('dialog', { name });

function keys(): HTMLElement {
  return screen.getByRole('region', { name: 'Conferência de evidências' }).querySelector<HTMLElement>('[tabindex="-1"]')!;
}

function markDecided(index: number) {
  const reviews = DETAILS['/api/tarefas/SPEC-001/TASK-01'].reviews!;
  reviews[index] = { ...reviews[index], status: 'conferida', reason: 'ok', reviewed_at: '2026-12-14T10:00:00Z' };
}

function accept() {
  fireEvent.click(screen.getByRole('button', { name: 'Aceitar' }));
  fireEvent.click(within(popover('Aceitar a evidência')).getByRole('button', { name: 'Aceitar' }));
}

function reject(reason: string) {
  fireEvent.click(screen.getByRole('button', { name: 'Recusar' }));
  fireEvent.input(within(popover('Recusar a evidência')).getByRole('textbox'), { target: { value: reason } });
  fireEvent.click(within(popover('Recusar a evidência')).getByRole('button', { name: 'Recusar' }));
}

function heading(): string {
  return screen.getByRole('heading', { level: 2 }).textContent ?? '';
}

describe('ConferencePage', () => {

  it('a explicação abre com a spec e a tarefa em link e o tipo ao lado do ID', async () => {
    mockApi();
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    const link = screen.getByRole('link', { name: 'SPEC-001 · TASK-01' });
    expect(link.getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-01');
    expect(link.parentElement?.textContent).toBe('SPEC-001 · TASK-01 · Casca');
    expect(within(screen.getByText('EV-01')).getByText('Log')).toBeTruthy();
    fireEvent.keyDown(keys(), { key: 'ArrowRight' });
    await screen.findByRole('heading', { name: 'Tela da casca' });
    fireEvent.keyDown(keys(), { key: 'ArrowRight' });
    await screen.findByRole('heading', { name: 'Log do Início' });
    expect(screen.getByRole('link', { name: 'SPEC-001 · TASK-02' }).parentElement?.textContent).toBe('SPEC-001 · TASK-02 · Início');
  });

  it('o link da tarefa leva à página dela', async () => {
    mockApi();
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    fireEvent.click(screen.getByRole('link', { name: 'SPEC-001 · TASK-01' }));
    expect(window.location.pathname).toBe('/tarefas/SPEC-001/TASK-01');
  });

  it('os botões da tela cheia mostram as teclas S, R e A', async () => {
    mockApi();
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    for (const [name, key] of [['Pular', 'S'], ['Recusar', 'R'], ['Aceitar', 'A']]) {
      expect(within(screen.getByRole('button', { name })).getByText(key).tagName).toBe('KBD');
    }
  });
  it('abre em tela cheia na primeira da fila com a posição e a barra por tarefa', async () => {
    mockApi();
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    expect(screen.getByRole('region', { name: 'Conferência de evidências' })).toBeTruthy();
    expect(document.querySelector('dialog')).toBeNull();
    expect(screen.getByText('1 de 3 · TASK-01: 1 de 2')).toBeTruthy();
    expect(screen.getByText('0 de 3 decididas')).toBeTruthy();
    expect(screen.getByRole('img', { name: 'Fila por tarefa. TASK-01: 2, TASK-02: 1' })).toBeTruthy();
  });

  it('começa na tarefa da entrada e mantém as outras na fila', async () => {
    mockApi();
    render(<ConferencePage entry={{ spec: 'SPEC-001', task: 'TASK-02', evidence: null }} version={0} />);
    await screen.findByRole('heading', { name: 'Log do Início' });
    expect(screen.getByText('1 de 3 · TASK-02: 1 de 1')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Próxima (→)' }));
    await screen.findByRole('heading', { name: 'Log da casca' });
    expect(screen.getByText('2 de 3 · TASK-01: 1 de 2')).toBeTruthy();
  });

  it('começa na evidência da entrada dentro da tarefa', async () => {
    mockApi();
    render(<ConferencePage entry={{ spec: 'SPEC-001', task: 'TASK-01', evidence: 'EV-02' }} version={0} />);
    await screen.findByRole('heading', { name: 'Tela da casca' });
    expect(screen.getByText('2 de 3 · TASK-01: 2 de 2')).toBeTruthy();
  });

  it('a entrada fora da fila começa no início da fila', async () => {
    mockApi();
    render(<ConferencePage entry={{ spec: 'SPEC-009', task: 'TASK-01', evidence: null }} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    expect(screen.getByText('1 de 3 · TASK-01: 1 de 2')).toBeTruthy();
  });

  it('aceitar leva à próxima evidência sem fechar a tela', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    accept();
    await screen.findByRole('heading', { name: 'Tela da casca' });
    expect(acceptEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-01', 'EV-01', 'h1', '');
    expect(screen.getByText('2 de 3 · TASK-01: 2 de 2')).toBeTruthy();
    expect(screen.getByText('1 de 3 decididas')).toBeTruthy();
    expect(window.location.pathname).toBe('/conferir');
  });

  it('na última da tarefa a seguinte entra sozinha com o aviso do resultado', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    vi.mocked(rejectEvidence).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    accept();
    await screen.findByRole('heading', { name: 'Tela da casca' });
    reject('falta o título');
    await screen.findByRole('heading', { name: 'Log do Início' });
    expect(screen.getByText('3 de 3 · TASK-02: 1 de 1')).toBeTruthy();
    expect(screen.getByText('2 de 3 decididas')).toBeTruthy();
    expect(screen.getByText('TASK-01: 1 aceita, 1 recusada. Próxima: TASK-02 · Início')).toBeTruthy();
    const bar = screen.getByRole('img', { name: 'Fila por tarefa. TASK-01: 2, TASK-02: 1' });
    expect(bar.firstElementChild?.matches('[data-tone="success"]')).toBe(true);
  });

  it('o aviso da troca some ao navegar', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={{ spec: 'SPEC-001', task: 'TASK-01', evidence: 'EV-02' }} version={0} />);
    await screen.findByRole('heading', { name: 'Tela da casca' });
    accept();
    await screen.findByRole('heading', { name: 'Log do Início' });
    expect(screen.getByText(/Próxima: TASK-02 · Início/)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Anterior (←)' }));
    await screen.findByRole('heading', { name: 'Tela da casca' });
    expect(screen.queryByText(/Próxima: TASK-02 · Início/)).toBeNull();
  });

  it('decidir a última da fila leva ao encerramento', async () => {
    mockApi(ONLY_TASK_02);
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log do Início' });
    accept();
    expect(await screen.findByRole('heading', { name: 'Conferência concluída' })).toBeTruthy();
    expect(heading()).toBe('Conferência concluída');
  });

  it('as setas percorrem a fila de uma tarefa para a outra', async () => {
    mockApi();
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    fireEvent.keyDown(keys(), { key: 'ArrowRight' });
    await screen.findByRole('heading', { name: 'Tela da casca' });
    fireEvent.keyDown(keys(), { key: 'ArrowRight' });
    await screen.findByRole('heading', { name: 'Log do Início' });
    expect(screen.getByText('3 de 3 · TASK-02: 1 de 1')).toBeTruthy();
    fireEvent.keyDown(keys(), { key: 'ArrowLeft' });
    await screen.findByRole('heading', { name: 'Tela da casca' });
    expect(screen.getByText('2 de 3 · TASK-01: 2 de 2')).toBeTruthy();
  });

  it('a posição não muda quando a fila é lida de novo', async () => {
    const first = mockApi();
    const { rerender } = render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    expect(first.mock.calls.filter(([url]) => url === '/api/conferencia')).toHaveLength(1);
    const second = mockApi(ONLY_TASK_02);
    rerender(<ConferencePage entry={NO_ENTRY} version={1} />);
    await waitFor(() => expect(second.mock.calls.some(([url]) => url === '/api/conferencia')).toBe(true));
    expect(screen.getByText('1 de 3 · TASK-01: 1 de 2')).toBeTruthy();
    expect(screen.getByText('0 de 3 decididas')).toBeTruthy();
  });

  it('fila vazia mostra Sem evidências a conferir', async () => {
    mockApi({ total: 0, tasks: [] });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    expect(await screen.findByText('Sem evidências a conferir')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Início' }));
    expect(window.location.pathname).toBe('/');
  });

  it('fechar volta ao Início', async () => {
    mockApi();
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    fireEvent.click(screen.getByRole('button', { name: 'Fechar (Esc)' }));
    expect(window.location.pathname).toBe('/');
  });
  it('pular deixa a evidência para o fim da fila sem decidir', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    fireEvent.click(screen.getByRole('button', { name: 'Pular' }));
    await screen.findByRole('heading', { name: 'Tela da casca' });
    expect(screen.getByText('1 de 3 · TASK-01: 1 de 2')).toBeTruthy();
    expect(screen.getByText('0 de 3 decididas')).toBeTruthy();
    expect(acceptEvidence).not.toHaveBeenCalled();
    fireEvent.keyDown(keys(), { key: 'ArrowRight' });
    await screen.findByRole('heading', { name: 'Log do Início' });
    fireEvent.keyDown(keys(), { key: 'ArrowRight' });
    await screen.findByRole('heading', { name: 'Log da casca' });
    expect(screen.getByText('3 de 3 · TASK-01: 2 de 2')).toBeTruthy();
  });

  it('pular na última da tarefa traz o aviso com a pulada', async () => {
    mockApi();
    render(<ConferencePage entry={{ spec: 'SPEC-001', task: 'TASK-01', evidence: 'EV-02' }} version={0} />);
    await screen.findByRole('heading', { name: 'Tela da casca' });
    fireEvent.click(screen.getByRole('button', { name: 'Pular' }));
    await screen.findByRole('heading', { name: 'Log do Início' });
    expect(screen.getByText('2 de 3 · TASK-02: 1 de 1')).toBeTruthy();
    expect(screen.getByText('TASK-01: 1 pulada. Próxima: TASK-02 · Início')).toBeTruthy();
  });

  it('S pula e A abre o aceite que Enter confirma', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    fireEvent.keyDown(keys(), { key: 's' });
    await screen.findByRole('heading', { name: 'Tela da casca' });
    fireEvent.keyDown(keys(), { key: 'a' });
    fireEvent.keyDown(within(popover('Aceitar a evidência')).getByRole('textbox'), { key: 'Enter', ctrlKey: true });
    expect(acceptEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-01', 'EV-02', 'h1', '');
    await screen.findByRole('heading', { name: 'Log do Início' });
  });

  it('R abre a recusa e Enter sem motivo não grava', async () => {
    mockApi();
    vi.mocked(rejectEvidence).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    fireEvent.keyDown(keys(), { key: 'r' });
    const field = within(popover('Recusar a evidência')).getByRole('textbox');
    fireEvent.keyDown(field, { key: 'Enter', ctrlKey: true });
    expect(rejectEvidence).not.toHaveBeenCalled();
    expect(screen.getByRole('alert').textContent).toBe('Obrigatório');
    fireEvent.input(field, { target: { value: 'falta o título' } });
    fireEvent.keyDown(field, { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(rejectEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-01', 'EV-01', 'h1', 'falta o título'));
  });

  it('na tela cheia o Enter sozinho quebra a linha e não grava', async () => {
    mockApi();
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    fireEvent.keyDown(keys(), { key: 'a' });
    const prevented = !fireEvent.keyDown(within(popover('Aceitar a evidência')).getByRole('textbox'), { key: 'Enter' });
    expect(prevented).toBe(false);
    expect(acceptEvidence).not.toHaveBeenCalled();
    expect(popover('Aceitar a evidência')).toBeTruthy();
  });

  it('Esc com a caixa aberta só cancela a caixa', async () => {
    mockApi();
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    fireEvent.keyDown(keys(), { key: 'a' });
    fireEvent.keyDown(within(popover('Aceitar a evidência')).getByRole('textbox'), { key: 'Escape' });
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(window.location.pathname).toBe('/conferir');
  });

  it('Esc sai e mantém o que já foi decidido', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    accept();
    await screen.findByRole('heading', { name: 'Tela da casca' });
    fireEvent.keyDown(keys(), { key: 'Escape' });
    expect(window.location.pathname).toBe('/');
    expect(acceptEvidence).toHaveBeenCalledTimes(1);
    expect(rejectEvidence).not.toHaveBeenCalled();
    expect(withdrawReview).not.toHaveBeenCalled();
  });

  it('voltar a uma decidida mostra o aval e Retirar', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    accept();
    await screen.findByRole('heading', { name: 'Tela da casca' });
    markDecided(0);
    fireEvent.click(screen.getByRole('button', { name: 'Anterior (←)' }));
    await screen.findByRole('heading', { name: 'Log da casca' });
    expect(screen.getByText(/Aval: “ok”/)).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Retirar conferência' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Aceitar' })).toBeNull();
  });

  it('retirar devolve a evidência às decididas a menos', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    vi.mocked(withdrawReview).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    accept();
    await screen.findByRole('heading', { name: 'Tela da casca' });
    markDecided(0);
    fireEvent.click(screen.getByRole('button', { name: 'Anterior (←)' }));
    await screen.findByRole('heading', { name: 'Log da casca' });
    fireEvent.click(screen.getByRole('button', { name: 'Retirar conferência' }));
    fireEvent.input(screen.getByRole('textbox', { name: 'Motivo da retirada' }), { target: { value: 'engano' } });
    fireEvent.click(within(popover('Retirar a decisão')).getByRole('button', { name: 'Retirar' }));
    await waitFor(() => expect(withdrawReview).toHaveBeenCalledWith('SPEC-001', 'TASK-01', 'EV-01', 'h1', 'engano'));
    expect(await screen.findByText('Decisão retirada: a evidência volta para A conferir.')).toBeTruthy();
    expect(screen.getByText('0 de 3 decididas')).toBeTruthy();
  });

  it('devolve o foco ao visor quando ele cai no corpo da página', async () => {
    mockApi();
    const { rerender } = render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Log da casca' });
    (document.activeElement as HTMLElement).blur();
    rerender(<ConferencePage entry={NO_ENTRY} version={1} />);
    await waitFor(() => expect(document.activeElement).toBe(keys()));
  });
});
