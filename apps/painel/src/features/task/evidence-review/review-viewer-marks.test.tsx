import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { acceptEvidence, rejectEvidence, type EvidenceReview as Review } from '../../../shared/api';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import { ReviewViewer } from './review-viewer';

vi.mock('../../../shared/api', async (original) => ({
  ...(await original<typeof import('../../../shared/api')>()),
  acceptEvidence: vi.fn(),
  rejectEvidence: vi.fn(),
  withdrawReview: vi.fn(),
}));

const LOG = '$ cmd\n# data: 2026-11-11T12:00:00Z\n# commit: 5a43c5a\n# código de saída: 0\ntest a ... ok\ntest b ... ok';
const MUST = ['A tela abre.', 'O título aparece.', 'Nada fica em branco.'];
const NOTES = {
  objective: 'Mostrar a conferência em duas colunas.',
  done: 'Montei as duas colunas.',
  covers: 'RF-35, CT-30',
  must: MUST,
  failsIf: 'A coluna da direita some.',
  edges: 'Em 400 px as colunas viram abas.',
};

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

function mockFiles(body: string = LOG) {
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response(body))));
}

function entry(over: Omit<Partial<EvidenceEntry>, 'review'> & { review?: Partial<Review> } = {}): EvidenceEntry {
  const name = over.name ?? 'saida.txt';
  const { review, ...rest } = over;
  return {
    name,
    id: 'EV-01',
    title: 'Testes do quadro passam',
    kind: 'automática',
    kindLabel: 'Log',
    category: 'a-conferir',
    file: { name, path: `x/${name}`, size: 100 },
    notes: { proof: 'Os testes passam.', excerpt: 'a linha `test a ... ok`.', failure: '`FAILED`.' },
    ...rest,
    review: { name, kind: 'automática', status: 'a conferir', reason: '', tool: 'pnpm', reproduce: 'pnpm exec vitest run', how: '', command: 'pnpm exec vitest run', sha256: 'h1', ...review },
  };
}

const RICH = () => entry({ notes: { ...NOTES } });

function open(current: EvidenceEntry, queued = false) {
  const queue = queued ? { position: '1 de 2', onDecided: vi.fn() } : undefined;
  return render(
    <ReviewViewer spec="SPEC-001" task="TASK-02" taskStatus="executed" entries={[current]} current={current} onNavigate={vi.fn()} onClose={vi.fn()} queue={queue} />,
  );
}

const side = () => within(screen.getByRole('region', { name: 'Explicação' }));
const main = () => within(screen.getByRole('region', { name: 'Evidência' }));
const mark = (item: number, name: 'Ok' | 'Falhou' | 'Não se aplica') => fireEvent.click(screen.getAllByRole('button', { name })[item - 1]);
const accept = () => screen.getByRole('button', { name: 'Aceitar' }) as HTMLButtonElement;
const reject = () => screen.getByRole('button', { name: 'Recusar' }) as HTMLButtonElement;

describe('ReviewViewer com marcas', () => {
  it('a explicação à esquerda traz objetivo, IDs cobertos e o que foi feito', async () => {
    mockFiles();
    open(RICH());
    for (const title of ['Objetivo', 'Cobre', 'O que foi feito']) expect(side().getByRole('heading', { name: title })).toBeTruthy();
    expect(side().getByText('Mostrar a conferência em duas colunas.')).toBeTruthy();
    expect(side().getByText('RF-35')).toBeTruthy();
    expect(side().getByText('CT-30')).toBeTruthy();
    expect(side().getByText('Montei as duas colunas.')).toBeTruthy();
    expect(side().getByText('pnpm exec vitest run', { selector: 'dd code' })).toBeTruthy();
    const done = within(side().getByRole('heading', { name: 'O que foi feito' }).parentElement!);
    await waitFor(() => expect(done.getByText('5a43c5a')).toBeTruthy());
    for (const term of ['Comando', 'Data', 'Commit', 'Código de saída']) expect(done.getByText(term, { selector: 'dt' })).toBeTruthy();
    expect(done.getByText('0', { selector: 'dd' })).toBeTruthy();
    expect(side().queryByRole('heading', { name: 'Deve acontecer' })).toBeNull();
  });

  it('a coluna da direita traz Deve acontecer, falha se e bordas', () => {
    mockFiles();
    open(RICH());
    expect(main().getByRole('heading', { name: 'Deve acontecer' })).toBeTruthy();
    expect(main().getByText('3. Nada fica em branco.')).toBeTruthy();
    expect(main().getByRole('heading', { name: 'É falha se' })).toBeTruthy();
    expect(main().getByText('A coluna da direita some.')).toBeTruthy();
    expect(main().getByRole('heading', { name: 'Casos de borda' })).toBeTruthy();
    expect(main().getByText('Em 400 px as colunas viram abas.')).toBeTruthy();
  });

  it('o aceite fica desligado com item sem marca e depois com item que falhou', () => {
    mockFiles();
    open(RICH());
    expect(accept().disabled).toBe(true);
    mark(1, 'Ok');
    mark(2, 'Ok');
    expect(accept().disabled).toBe(true);
    expect(screen.getByText('Marque o item 3 para aceitar.')).toBeTruthy();
    mark(3, 'Falhou');
    expect(accept().disabled).toBe(true);
    expect(screen.getByText('Item 3 falhou: só a recusa segue.')).toBeTruthy();
    expect(reject().disabled).toBe(false);
  });

  it('a recusa com item falhou manda as marcas e cita o item no texto da caixa', async () => {
    mockFiles();
    vi.mocked(rejectEvidence).mockResolvedValue({ ok: true });
    open(RICH());
    mark(1, 'Ok');
    mark(2, 'Ok');
    mark(3, 'Falhou');
    fireEvent.click(reject());
    const box = screen.getByRole('dialog', { name: 'Recusar a evidência' });
    expect(box.textContent).toContain('Item 3 falhou: o painel grava o número no começo do motivo.');
    fireEvent.input(within(box).getByRole('textbox'), { target: { value: 'A tela abre em branco' } });
    fireEvent.click(within(box).getByRole('button', { name: 'Recusar' }));
    await waitFor(() => expect(rejectEvidence).toHaveBeenCalledTimes(1));
    expect(rejectEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-02', 'EV-01', 'h1', 'A tela abre em branco', { '1': 'ok', '2': 'ok', '3': 'falhou' });
  });

  it('com todos os itens marcados o aceite manda as marcas ao servidor', async () => {
    mockFiles();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    open(RICH());
    mark(1, 'Ok');
    mark(2, 'Não se aplica');
    mark(3, 'Ok');
    expect(accept().disabled).toBe(false);
    fireEvent.click(accept());
    fireEvent.click(within(screen.getByRole('dialog', { name: 'Aceitar a evidência' })).getByRole('button', { name: 'Aceitar' }));
    await waitFor(() => expect(acceptEvidence).toHaveBeenCalledTimes(1));
    expect(acceptEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-02', 'EV-01', 'h1', '', { '1': 'ok', '2': 'na', '3': 'ok' });
  });

  it('evidência com objetivo e sem Deve segue sem marcas e manda o aceite como antes', async () => {
    mockFiles();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    open(entry({ notes: { objective: 'Só o objetivo.', failsIf: 'Quebra.' } }));
    expect(side().getByRole('heading', { name: 'Objetivo' })).toBeTruthy();
    expect(screen.queryByText('Deve acontecer')).toBeNull();
    expect(accept().disabled).toBe(false);
    fireEvent.click(accept());
    fireEvent.click(within(screen.getByRole('dialog', { name: 'Aceitar a evidência' })).getByRole('button', { name: 'Aceitar' }));
    await waitFor(() => expect(acceptEvidence).toHaveBeenCalledTimes(1));
    expect(vi.mocked(acceptEvidence).mock.calls[0]).toEqual(['SPEC-001', 'TASK-02', 'EV-01', 'h1', '']);
  });

  it('a tecla A não abre o aceite com o aceite desligado', () => {
    mockFiles();
    const { container } = open(RICH(), true);
    fireEvent.keyDown(container.firstElementChild!, { key: 'a' });
    expect(screen.queryByRole('dialog')).toBeNull();
    mark(1, 'Ok');
    mark(2, 'Ok');
    mark(3, 'Ok');
    fireEvent.keyDown(container.firstElementChild!, { key: 'a' });
    expect(screen.getByRole('dialog', { name: 'Aceitar a evidência' })).toBeTruthy();
  });

  it('evidência já conferida mostra os itens sem botões de marca', () => {
    mockFiles();
    open(entry({ notes: { ...NOTES }, review: { status: 'conferida', reason: 'ok', reviewed_at: '2026-12-14T10:00:00Z' } }));
    expect(main().getByText('2. O título aparece.')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Falhou' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Ok' })).toBeNull();
  });

  it('evidência antiga com Falha mostra só Sinais de falha', () => {
    mockFiles();
    open(entry());
    expect(screen.queryByText('É falha se')).toBeNull();
    expect(screen.getByRole('heading', { name: 'Sinais de falha' })).toBeTruthy();
  });

  it('as marcas somem ao trocar de evidência', () => {
    mockFiles();
    const first = RICH();
    const second = { ...RICH(), name: 'outra.txt', id: 'EV-02', file: { name: 'outra.txt', path: 'x/outra.txt', size: 100 } };
    const props = { spec: 'SPEC-001', task: 'TASK-02', taskStatus: 'executed', entries: [first, second], onNavigate: vi.fn(), onClose: vi.fn() };
    const { rerender } = render(<ReviewViewer {...props} current={first} />);
    mark(1, 'Ok');
    expect(screen.getAllByRole('button', { name: 'Ok' })[0].getAttribute('aria-pressed')).toBe('true');
    rerender(<ReviewViewer {...props} current={second} />);
    expect(screen.getAllByRole('button', { name: 'Ok' })[0].getAttribute('aria-pressed')).toBe('false');
  });
});
