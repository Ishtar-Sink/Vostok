import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { acceptEvidence, rejectEvidence, type TaskDetail } from '../../shared/api';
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
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

const EVIDENCES = [
  { id: 'EV-01', title: 'Duas colunas', type: 'log' as const, notes: {}, hash: 'h1' },
  { id: 'EV-02', title: 'Outra tela', type: 'log' as const, notes: {}, hash: 'h2' },
];
const QUEUE: ConferenceQueue = { total: 2, tasks: [{ spec: 'SPEC-001', spec_title: 'Painel', task: 'TASK-01', task_title: 'Casca', evidences: EVIDENCES }] };
const NO_ENTRY = { spec: null, task: null, evidence: null };

const VERIFICATION = `### Evidências

- \`log.txt\` (automática): \`true\`
  - Título: Duas colunas
  - Objetivo: Mostrar a conferência em duas colunas.
  - Feito: Montei as colunas.
  - Deve:
    1. A tela abre.
    2. O título aparece.
    3. Nada fica em branco.
  - Falha se: A coluna some.
  - Bordas: Em 400 px viram abas.
- \`outra.txt\` (automática): \`true\`
  - Título: Outra tela
`;

const DETAIL: TaskDetail = {
  spec: 'SPEC-001',
  state: { id: 'TASK-01', status: 'awaiting_review' },
  files: { verificacao: VERIFICATION },
  evidence: [
    { name: 'log.txt', path: 'x/TASK-01/log.txt', size: 100 },
    { name: 'outra.txt', path: 'x/TASK-01/outra.txt', size: 100 },
  ],
  reviews: [
    { id: 'EV-01', name: 'log.txt', kind: 'automática', status: 'a conferir', reason: '', sha256: 'h1' },
    { id: 'EV-02', name: 'outra.txt', kind: 'automática', status: 'a conferir', reason: '', sha256: 'h2' },
  ],
};

function mockApi() {
  vi.stubGlobal(
    'fetch',
    vi.fn((url: string) => {
      if (url === '/api/conferencia') return Promise.resolve(Response.json(QUEUE));
      if (url === '/api/visao') return Promise.resolve(Response.json({ project: 'Exemplo', specs: [], archived: [] }));
      if (url === '/api/tarefas/SPEC-001/TASK-01') return Promise.resolve(Response.json(DETAIL));
      return Promise.resolve(new Response('test a ... ok'));
    }),
  );
}

const mark = (item: number, name: 'Ok' | 'Falhou') => fireEvent.click(screen.getAllByRole('button', { name })[item - 1]);
const accept = () => screen.getByRole('button', { name: 'Aceitar' }) as HTMLButtonElement;

describe('Conferência em tela cheia com marcas', () => {
  it('a tela cheia mostra as duas colunas e liga o aceite só com todas as marcas', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Duas colunas' });
    const side = within(screen.getByRole('region', { name: 'Explicação' }));
    const main = within(screen.getByRole('region', { name: 'Evidência' }));
    expect(side.getByRole('heading', { name: 'Objetivo' })).toBeTruthy();
    expect(side.getByRole('heading', { name: 'O que foi feito' })).toBeTruthy();
    expect(main.getByRole('heading', { name: 'Deve acontecer' })).toBeTruthy();
    expect(main.getByRole('heading', { name: 'É falha se' })).toBeTruthy();
    expect(main.getByRole('heading', { name: 'Casos de borda' })).toBeTruthy();
    expect(accept().disabled).toBe(true);
    mark(1, 'Ok');
    mark(2, 'Ok');
    expect(accept().disabled).toBe(true);
    mark(3, 'Ok');
    expect(accept().disabled).toBe(false);
    fireEvent.click(accept());
    fireEvent.click(within(screen.getByRole('dialog', { name: 'Aceitar a evidência' })).getByRole('button', { name: 'Aceitar' }));
    await waitFor(() => expect(acceptEvidence).toHaveBeenCalledTimes(1));
    expect(acceptEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-01', 'EV-01', 'h1', '', { '1': 'ok', '2': 'ok', '3': 'ok' });
  });

  it('a recusa na tela cheia grava com a marca de falhou e segue para a próxima', async () => {
    mockApi();
    vi.mocked(rejectEvidence).mockResolvedValue({ ok: true });
    render(<ConferencePage entry={NO_ENTRY} version={0} />);
    await screen.findByRole('heading', { name: 'Duas colunas' });
    mark(1, 'Ok');
    mark(2, 'Ok');
    mark(3, 'Falhou');
    expect(accept().disabled).toBe(true);
    fireEvent.click(screen.getByRole('button', { name: 'Recusar' }));
    const box = screen.getByRole('dialog', { name: 'Recusar a evidência' });
    fireEvent.input(within(box).getByRole('textbox'), { target: { value: 'Fica em branco' } });
    fireEvent.click(within(box).getByRole('button', { name: 'Recusar' }));
    await waitFor(() => expect(rejectEvidence).toHaveBeenCalledTimes(1));
    expect(rejectEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-01', 'EV-01', 'h1', 'Fica em branco', { '1': 'ok', '2': 'ok', '3': 'falhou' });
    await screen.findByRole('heading', { name: 'Outra tela' });
  });
});
