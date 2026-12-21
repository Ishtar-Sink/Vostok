import axe from 'axe-core';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { acceptEvidence, rejectEvidence, type TaskDetail } from '../../shared/api';
import type { ConferenceQueue } from '../../shared/review-queue-api';
import type { QuestionScope } from '../questions/questions-scopes';
import { ConferencePage } from './conference-page';

vi.mock('../../shared/api', async (original) => ({
  ...(await original<typeof import('../../shared/api')>()),
  acceptEvidence: vi.fn(),
  rejectEvidence: vi.fn(),
}));

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});

beforeEach(() => {
  window.history.pushState(null, '', '/conferir');
  vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
  vi.mocked(rejectEvidence).mockResolvedValue({ ok: true });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

const ev = (id: string, title: string) => ({ id, title, type: 'log' as const, notes: {}, hash: 'h1' });
const queueTask = (task: string, title: string, evidence: string) => ({ spec: 'SPEC-001', spec_title: 'Painel', task, task_title: title, evidences: [ev('EV-01', evidence)] });
const QUEUE: ConferenceQueue = { total: 3, tasks: [queueTask('TASK-01', 'Casca', 'Log da casca'), queueTask('TASK-02', 'Início', 'Log do Início'), queueTask('TASK-03', 'Busca', 'Log da busca')] };
const OVERVIEW = {
  project: 'Exemplo',
  specs: [{ meta: { id: 'SPEC-001', title: 'Painel', status: 'planned' }, plan: true, tasks: [{ id: 'TASK-08', title: 'A', status: 'pending' }, { id: 'TASK-09', title: 'B', status: 'pending' }] }],
  archived: [],
};

function detail(task: string, title: string): TaskDetail {
  return {
    spec: 'SPEC-001',
    state: { id: task, status: 'awaiting_review' },
    files: { verificacao: `### Evidências\n\n- \`log.txt\` (automática): \`true\`\n  - Título: ${title}\n` },
    evidence: [{ name: 'log.txt', path: `x/${task}/log.txt`, size: 100 }],
    reviews: [{ id: 'EV-01', name: 'log.txt', kind: 'automática', status: 'a conferir', reason: '', sha256: 'h1' }],
  };
}

async function openQueue(queue: ConferenceQueue = QUEUE, escopos: QuestionScope[] = []) {
  vi.stubGlobal('fetch', vi.fn((url: string) => {
    const task = queue.tasks.find((item) => url === `/api/tarefas/${item.spec}/${item.task}`);
    if (task) return Promise.resolve(Response.json(detail(task.task, task.evidences[0].title)));
    if (url === '/api/conferencia') return Promise.resolve(Response.json(queue));
    if (url === '/api/visao') return Promise.resolve(Response.json(OVERVIEW));
    if (url === '/api/perguntas') return Promise.resolve(Response.json({ escopos }));
    return Promise.resolve(new Response('test a ... ok'));
  }));
  render(<ConferencePage entry={{ spec: null, task: null, evidence: null }} version={0} />);
}

const evidence = (title: string) => screen.findByRole('heading', { name: title });
const skip = () => fireEvent.click(screen.getByRole('button', { name: 'Pular' }));

function decide(button: 'Aceitar' | 'Recusar', reason: string) {
  fireEvent.click(screen.getByRole('button', { name: button }));
  const box = within(screen.getByRole('dialog', { name: `${button} a evidência` }));
  fireEvent.input(box.getByRole('textbox'), { target: { value: reason } });
  fireEvent.click(box.getByRole('button', { name: button }));
}

const results = () => within(screen.getByRole('list', { name: 'Resultado por tarefa' })).getAllByRole('listitem').map((item) => item.textContent);

describe('encerramento da conferência', () => {
  it('com tudo decidido mostra o total, o resultado por tarefa e a frase', async () => {
    await openQueue();
    await evidence('Log da casca');
    decide('Aceitar', 'ok');
    await evidence('Log do Início');
    decide('Recusar', 'falta o título');
    await evidence('Log da busca');
    decide('Aceitar', '');
    expect(await evidence('Conferência concluída')).toBeTruthy();
    expect(screen.getByText('2 aceitas · 1 recusada · 3 tarefas')).toBeTruthy();
    expect(results()).toEqual([
      'SPEC-001 · TASK-01 Casca1 aceitapronta para finalizar',
      'SPEC-001 · TASK-02 Início1 recusadavolta para correção',
      'SPEC-001 · TASK-03 Busca1 aceitapronta para finalizar',
    ]);
    expect(screen.getByText('conferi a SPEC-001')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Conferir puladas' })).toBeNull();
  });

  it('com puladas fica incompleta, e Conferir puladas volta só a elas na ordem da fila', async () => {
    await openQueue();
    await evidence('Log da casca');
    skip();
    await evidence('Log do Início');
    decide('Aceitar', '');
    await evidence('Log da busca');
    skip();
    expect(await evidence('Conferência incompleta')).toBeTruthy();
    expect(screen.getByText('1 aceita · 2 puladas · 3 tarefas')).toBeTruthy();
    expect(screen.getByText('2 evidências puladas')).toBeTruthy();
    expect(results()[0]).toBe('SPEC-001 · TASK-01 Casca1 puladaconferência incompleta');
    fireEvent.click(screen.getByRole('button', { name: 'Conferir puladas' }));
    await evidence('Log da casca');
    expect(screen.getByText('1 de 3 decididas')).toBeTruthy();
    decide('Aceitar', '');
    await evidence('Log da busca');
    decide('Aceitar', '');
    expect(await evidence('Conferência concluída')).toBeTruthy();
    expect(screen.getByText('3 aceitas · 3 tarefas')).toBeTruthy();
    expect(acceptEvidence).toHaveBeenCalledTimes(3);
  });

  it('o botão de saída mostra as pendências do Início e leva a ele', async () => {
    await openQueue({ total: 1, tasks: [QUEUE.tasks[0]] });
    await evidence('Log da casca');
    skip();
    fireEvent.click(await screen.findByRole('button', { name: 'Início (2 pendências)' }));
    expect(window.location.pathname).toBe('/');
  });

  it('o botão de saída soma os escopos com perguntas em aberto, como o Início', async () => {
    await openQueue({ total: 1, tasks: [QUEUE.tasks[0]] }, [{ escopo: 'SPEC-005', titulo: 'Painel novo', abertas: 4 }]);
    await evidence('Log da casca');
    skip();
    expect(await screen.findByRole('button', { name: 'Início (3 pendências)' })).toBeTruthy();
  });

  it('copia a frase para o chat', async () => {
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } });
    await openQueue({ total: 1, tasks: [QUEUE.tasks[0]] });
    await evidence('Log da casca');
    decide('Aceitar', '');
    fireEvent.click(await screen.findByRole('button', { name: 'Copiar a frase “conferi a SPEC-001”' }));
    expect(writeText).toHaveBeenCalledWith('conferi a SPEC-001');
  });

  it('o título recebe o foco, Esc sai e o axe passa', async () => {
    await openQueue({ total: 1, tasks: [QUEUE.tasks[0]] });
    await evidence('Log da casca');
    skip();
    const title = await evidence('Conferência incompleta');
    await waitFor(() => expect(document.activeElement).toBe(title));
    expect((await axe.run(screen.getByRole('region', { name: 'Conferência de evidências' }))).violations).toEqual([]);
    fireEvent.keyDown(title, { key: 'Escape' });
    expect(window.location.pathname).toBe('/');
  });

  it('sem nada na fila diz Sem evidências a conferir, sem resultado nem frase', async () => {
    await openQueue({ total: 0, tasks: [] });
    expect(await evidence('Sem evidências a conferir')).toBeTruthy();
    expect(screen.queryByRole('list')).toBeNull();
    expect(screen.queryByText('Próximo passo')).toBeNull();
    expect(await screen.findByRole('button', { name: 'Início (2 pendências)' })).toBeTruthy();
  });
});
