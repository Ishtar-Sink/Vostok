import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import type { EvidenceEntry, EvidenceNotes } from '../evidence-list/evidence-items';
import { ReviewViewer } from '../evidence-review/review-viewer';
import { heldDrafts } from './use-case-answers';

const NOTE_PAUSE_MS = 600;
const SAVED = 'Marcas e notas salvas.';
const SAVE_FAILURE = 'Não foi possível salvar as marcas';
const KEEP_BEFORE = 'O resultado de antes pode ser trocado, mas não apagado.';

type Status = NonNullable<EvidenceEntry['review']>['status'];
type Texts = Record<string, string>;

const SCRIPT: EvidenceNotes = {
  steps: ['Abrir o jogo.'],
  before: ['O jogo abre.'],
  must: ['A fase abre.', 'Tocar em `Cadastro` abre a tela.'],
  edgeItems: ['Sem internet.', 'Pouca bateria.'],
};

interface Call {
  url: string;
  method: string;
  body: { marcas?: Texts; notas?: Texts; texto?: string; sha256?: string };
}

/** Servidor em memória: troca o andamento inteiro a cada gravação, corta os espaços das notas e muda o hash. */
class Panel {
  calls: Call[] = [];
  marks: Texts = {};
  notes: Texts = {};
  missingReason = '';
  version = 1;
  /** Resposta própria do teste, no lugar da normal. */
  answer: (call: Call) => Promise<Response> | Response | undefined = () => undefined;

  progress() {
    return new Response(JSON.stringify({ id: 'EV-01', arquivo: 'jogo.md', sha256: `h${this.version}`, marcas: this.marks, notas: this.notes, motivo_sem_antes: this.missingReason, anexos: [], avisos: [] }));
  }

  store({ marcas = {}, notas = {} }: Call['body']) {
    this.marks = marcas;
    this.notes = Object.fromEntries(Object.entries(notas).map(([item, text]) => [item, text.trim()]).filter(([, text]) => text));
    this.version += 1;
  }

  handle = (url: string, init?: RequestInit): Promise<Response> => {
    const call: Call = { url, method: init?.method ?? 'GET', body: init?.body ? JSON.parse(String(init.body)) : {} };
    this.calls.push(call);
    const own = this.answer(call);
    if (own) return Promise.resolve(own);
    if (call.method === 'POST' && url.endsWith('/andamento')) this.store(call.body);
    return Promise.resolve(this.progress());
  };

  posts = (route: string) => this.calls.filter(({ method, url }) => method === 'POST' && url.endsWith(`/${route}`)).map(({ body }) => body);
  saves = () => this.posts('andamento');
}

let panel: Panel;

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
});

beforeEach(() => {
  panel = new Panel();
  vi.stubGlobal('fetch', vi.fn(panel.handle));
});

afterEach(() => {
  cleanup();
  heldDrafts.clear();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

function entry({ notes = SCRIPT, status = 'falta testar' as Status, reason = '', id = 'EV-01', sha256 = 'h0' } = {}): EvidenceEntry {
  const name = `${id}.md`;
  return { name, id, title: `Teste ${id}`, kind: 'manual', kindLabel: 'Manual', category: 'a-conferir', notes, review: { id, name, kind: 'manual', status, reason, sha256 } };
}

const group = (item: string) => within(screen.getByRole('group', { name: new RegExp(`^${item}\\. `) }));
const option = (item: string, name: string) => group(item).getByRole('button', { name });
const mark = (item: string, name: string) => fireEvent.click(option(item, name));
const pressed = (item: string) => group(item).getAllByRole('button').filter((button) => button.getAttribute('aria-pressed') === 'true').map((button) => button.textContent);
const field = (item: string) => screen.getByRole('textbox', { name: new RegExp(`do item ${item}$`) }) as HTMLTextAreaElement;
const write = (item: string, value: string) => fireEvent.change(field(item), { target: { value } });
const action = (name: string) => screen.queryByRole('button', { name }) as HTMLButtonElement | null;

function viewer(current: EvidenceEntry, taskStatus = 'awaiting_review', archived = false) {
  return <ReviewViewer spec="SPEC-001" task="TASK-02" taskStatus={taskStatus} archived={archived} entries={[current]} current={current} onNavigate={vi.fn()} onClose={vi.fn()} />;
}

/** O caso aberto, com o andamento já lido. */
async function open(current = entry(), taskStatus?: string) {
  const view = render(viewer(current, taskStatus));
  await screen.findAllByText(/^Nenhum anexo/);
  return view;
}

const annotate = (item: string) => fireEvent.click(screen.getByRole('button', { name: `Anotar o item ${item}` }));
const settle = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms).then(() => undefined));

/** Resposta que só chega quando o teste chama `finish`. */
function held() {
  let finish: (response: Response) => void = () => undefined;
  const response = new Promise<Response>((resolve) => (finish = resolve));
  return { response, finish: (value: Response) => act(async () => finish(value)) };
}

/** Segura a primeira gravação do andamento até o teste soltar. */
function holdFirstSave() {
  const first = held();
  let waiting = true;
  panel.answer = ({ method, url, body }) => {
    if (!waiting || method !== 'POST' || !url.endsWith('/andamento')) return undefined;
    waiting = false;
    panel.store(body);
    return first.response;
  };
  return first;
}

function failSaves(message: string) {
  panel.answer = ({ method, url }) => (method === 'POST' && url.endsWith('/andamento') ? new Response(message, { status: 500 }) : undefined);
}

async function acceptAll() {
  fireEvent.click(action('Aceitar') as HTMLButtonElement);
  fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: /^Aceitar/ }));
}

describe('marcas e notas salvas', () => {
  it('mostra ao reabrir as marcas e as notas salvas', async () => {
    const first = await open();
    mark('1', 'Ok');
    mark('B1', 'Bloqueado');
    write('B1', 'O aparelho não desliga a internet.');
    fireEvent.blur(field('B1'));
    await waitFor(() => expect(panel.notes).toEqual({ B1: 'O aparelho não desliga a internet.' }));
    first.unmount();
    await open();
    expect(['1', '2', 'B1', 'B2'].map(pressed)).toEqual([['Ok'], [], ['Bloqueado'], []]);
    expect(field('B1').value).toBe('O aparelho não desliga a internet.');
  });

  it('grava todas as marcas e notas a cada marca', async () => {
    panel.marks = { A1: 'ok', '1': 'falhou', '9': 'ok' };
    panel.notes = { '1': 'Fechou sozinho.', '9': 'Item que saiu do roteiro.' };
    await open();
    mark('B1', 'Não se aplica');
    await waitFor(() => expect(panel.saves()).toHaveLength(1));
    expect(panel.saves()[0]).toEqual({ marcas: { A1: 'ok', '1': 'falhou', B1: 'na' }, notas: { '1': 'Fechou sozinho.' } });
    mark('1', 'Falhou');
    await waitFor(() => expect(panel.saves()).toHaveLength(2));
    expect(panel.saves()[1].marcas).toEqual({ A1: 'ok', B1: 'na' });
  });

  it('grava a nota depois da pausa e ao sair do campo', async () => {
    await open();
    vi.useFakeTimers();
    annotate('1');
    write('1', 'Demorou');
    await settle(NOTE_PAUSE_MS - 1);
    write('1', 'Demorou um pouco');
    await settle(NOTE_PAUSE_MS - 1);
    expect(panel.saves()).toEqual([]);
    await settle(1);
    expect(panel.saves()).toEqual([{ marcas: {}, notas: { '1': 'Demorou um pouco' } }]);
    write('1', 'Demorou muito');
    fireEvent.blur(field('1'));
    await settle();
    expect(panel.saves()).toHaveLength(2);
    expect(panel.saves()[1].notas).toEqual({ '1': 'Demorou muito' });
    await settle(NOTE_PAUSE_MS);
    expect(panel.saves()).toHaveLength(2);
  });

  it('espera a gravação em andamento e manda só o último estado', async () => {
    const first = holdFirstSave();
    await open();
    mark('1', 'Ok');
    mark('2', 'Falhou');
    mark('2', 'Ok');
    mark('B1', 'Ok');
    await waitFor(() => expect(panel.saves()).toHaveLength(1));
    expect(panel.saves()[0].marcas).toEqual({ '1': 'ok' });
    await first.finish(panel.progress());
    await waitFor(() => expect(panel.marks).toEqual({ '1': 'ok', '2': 'ok', B1: 'ok' }));
    expect(panel.saves()).toHaveLength(2);
    expect(['1', '2', 'B1'].map(pressed)).toEqual([['Ok'], ['Ok'], ['Ok']]);
  });

  it('o aviso ao vivo não apaga a nota que está sendo digitada', async () => {
    const view = await open();
    vi.useFakeTimers();
    annotate('1');
    write('1', 'Demorou ');
    await settle(NOTE_PAUSE_MS);
    expect(panel.notes).toEqual({ '1': 'Demorou' });
    view.rerender(viewer(entry({ sha256: 'h9' })));
    await settle();
    expect(field('1').value).toBe('Demorou ');
    fireEvent.blur(field('1'));
    await settle();
    expect(field('1').value).toBe('Demorou');
  });

  it('mostra o estado de outra aba na próxima leitura', async () => {
    const view = await open();
    mark('1', 'Ok');
    await screen.findByText(SAVED);
    panel.marks = { '1': 'falhou', '2': 'ok' };
    panel.notes = { '1': 'Fechou na outra aba.' };
    view.rerender(viewer(entry({ sha256: 'h9' })));
    await waitFor(() => expect(pressed('1')).toEqual(['Falhou']));
    expect(pressed('2')).toEqual(['Ok']);
    expect(field('1').value).toBe('Fechou na outra aba.');
  });

  it('a falha ao salvar aparece e mantém a marca até tentar de novo', async () => {
    failSaves('disco cheio; nada foi gravado');
    await open();
    mark('1', 'Ok');
    const failure = within(await screen.findByRole('alert'));
    expect(failure.getByText(SAVE_FAILURE)).toBeTruthy();
    expect(failure.getByText('disco cheio; nada foi gravado')).toBeTruthy();
    expect(pressed('1')).toEqual(['Ok']);
    expect(screen.queryByText(SAVED)).toBeNull();
    panel.answer = () => undefined;
    fireEvent.click(failure.getByRole('button', { name: 'Tentar de novo' }));
    expect(await screen.findByText(SAVED)).toBeTruthy();
    expect(screen.queryByRole('alert')).toBeNull();
    expect(panel.marks).toEqual({ '1': 'ok' });
  });

  it('grava a nota pendente ao trocar de caso', async () => {
    const view = await open();
    annotate('1');
    write('1', 'Demorou');
    const other = { id: 'EV-02', arquivo: 'outro.md', sha256: 'h0', marcas: {}, notas: {}, motivo_sem_antes: '', anexos: [], avisos: [] };
    panel.answer = ({ url }) => (url.includes('/EV-02') ? new Response(JSON.stringify(other)) : undefined);
    view.rerender(viewer(entry({ id: 'EV-02' })));
    await waitFor(() => expect(panel.saves()).toEqual([{ marcas: {}, notas: { '1': 'Demorou' } }]));
    expect(panel.calls.filter(({ method }) => method === 'POST').map(({ url }) => url)).toEqual(['/api/tarefas/SPEC-001/TASK-02/evidencias/EV-01/andamento']);
    expect(screen.queryByRole('textbox')).toBeNull();
  });

  it('o rascunho que falhou não apaga o que já estava salvo', async () => {
    panel.marks = { '2': 'ok', B1: 'ok' };
    panel.notes = { '2': 'Abriu rápido.' };
    failSaves('sem conexão');
    const view = await open();
    mark('1', 'Ok');
    await screen.findByText('sem conexão');
    view.rerender(viewer(entry({ id: 'EV-02' })));
    await waitFor(() => expect(panel.saves()).toHaveLength(2));
    await act(async () => undefined);
    panel.answer = ({ method }) => (method === 'GET' ? new Response('sem conexão', { status: 500 }) : undefined);
    view.rerender(viewer(entry()));
    await screen.findByText('Não foi possível ler os anexos');
    view.rerender(viewer(entry({ id: 'EV-02' })));
    await act(async () => undefined);
    expect(panel.saves()).toHaveLength(2);
    expect(panel.marks).toEqual({ '2': 'ok', B1: 'ok' });
    panel.answer = () => undefined;
    view.rerender(viewer(entry()));
    fireEvent.click(await screen.findByRole('button', { name: 'Tentar de novo' }));
    await waitFor(() => expect(panel.marks).toEqual({ '1': 'ok', '2': 'ok', B1: 'ok' }));
    expect(panel.notes).toEqual({ '2': 'Abriu rápido.' });
  });

  it('a nota que não foi salva volta com a falha ao reabrir a tela', async () => {
    failSaves('sem conexão');
    const first = await open();
    annotate('1');
    write('1', 'Demorou');
    first.unmount();
    await waitFor(() => expect(panel.saves()).toHaveLength(1));
    await act(async () => undefined);
    const second = await open();
    expect(field('1').value).toBe('Demorou');
    expect(within(screen.getByRole('alert')).getByText('sem conexão')).toBeTruthy();
    panel.answer = () => undefined;
    fireEvent.click(screen.getByRole('button', { name: 'Tentar de novo' }));
    expect(await screen.findByText(SAVED)).toBeTruthy();
    expect(panel.notes).toEqual({ '1': 'Demorou' });
    second.unmount();
    await act(async () => undefined);
    await open();
    expect(screen.queryByText(SAVED)).toBeNull();
  });

  it('reaberta durante a gravação, a tela mostra o que foi gravado', async () => {
    const first = held();
    panel.answer = ({ method, url }) => (method === 'POST' && url.endsWith('/andamento') ? first.response : undefined);
    const before = await open();
    mark('1', 'Ok');
    await waitFor(() => expect(panel.saves()).toHaveLength(1));
    before.unmount();
    await open();
    panel.store(panel.saves()[0]);
    panel.answer = () => undefined;
    await first.finish(panel.progress());
    expect(pressed('1')).toEqual(['Ok']);
    mark('2', 'Ok');
    await waitFor(() => expect(panel.marks).toEqual({ '1': 'ok', '2': 'ok' }));
  });

  it('a marca trocada durante a espera cancela o aceite', async () => {
    panel.marks = { '1': 'ok', '2': 'ok', B1: 'ok' };
    const first = holdFirstSave();
    await open();
    mark('B2', 'Ok');
    await acceptAll();
    mark('1', 'Falhou');
    await first.finish(panel.progress());
    await waitFor(() => expect(within(screen.getByRole('dialog')).getByRole('alert').textContent).toBe('As marcas mudaram durante a gravação. Confira e confirme de novo.'));
    expect(panel.marks).toMatchObject({ '1': 'falhou' });
    expect(panel.posts('aceitar')).toEqual([]);
  });

  it('a decisão espera a gravação e usa o hash dela', async () => {
    panel.marks = { '1': 'ok', '2': 'ok', B1: 'ok' };
    const first = holdFirstSave();
    await open();
    mark('B2', 'Ok');
    await acceptAll();
    await act(async () => undefined);
    expect(panel.posts('aceitar')).toEqual([]);
    await first.finish(panel.progress());
    await waitFor(() => expect(panel.posts('aceitar')).toHaveLength(1));
    expect(panel.posts('aceitar')[0]).toEqual({ texto: '', sha256: 'h2', marcas: { '1': 'ok', '2': 'ok', B1: 'ok', B2: 'ok' } });
  });

  it('a decisão não segue quando a gravação falha', async () => {
    panel.marks = { '1': 'ok', '2': 'ok', B1: 'ok' };
    failSaves('disco cheio');
    await open();
    mark('B2', 'Ok');
    await acceptAll();
    await waitFor(() => expect(within(screen.getByRole('dialog')).getByRole('alert').textContent).toBe('disco cheio'));
    expect(panel.posts('aceitar')).toEqual([]);
  });

  it('não grava em caso decidido nem em tarefa fechada', async () => {
    panel.marks = { '1': 'ok' };
    const closed: [EvidenceEntry, string][] = [
      [entry({ status: 'conferida' }), 'awaiting_review'],
      [entry({ status: 'bloqueada', reason: 'Sem aparelho.' }), 'awaiting_review'],
      [entry(), 'done'],
      [entry(), 'cancelled'],
    ];
    for (const [current, taskStatus] of closed) {
      await open(current, taskStatus);
      expect(screen.queryByRole('button', { name: 'Ok' })).toBeNull();
      expect(screen.queryByRole('button', { name: /^Anotar/ })).toBeNull();
      cleanup();
    }
    const view = await open();
    vi.useFakeTimers();
    annotate('2');
    write('2', 'Decidido em outra aba');
    view.rerender(viewer(entry({ status: 'conferida' })));
    await settle(NOTE_PAUSE_MS);
    view.unmount();
    expect(panel.saves()).toEqual([]);
  });

  it('antes do início só os itens do Antes recebem marca', async () => {
    for (const status of ['pending', 'approved', 'queued']) {
      panel.marks = {};
      await open(entry(), status);
      expect(screen.getAllByRole('button', { name: 'Ok' })).toHaveLength(1);
      mark('A1', 'Ok');
      await waitFor(() => expect(panel.marks).toEqual({ A1: 'ok' }));
      expect(action('Aceitar')).toBeNull();
      expect(action('Recusar')).toBeNull();
      cleanup();
    }
    await open(entry(), 'in_progress');
    expect(screen.getAllByRole('button', { name: 'Ok' })).toHaveLength(5);
  });

  it('o resultado de antes pode ser trocado e não apagado', async () => {
    panel.marks = { A1: 'ok' };
    await open();
    mark('A1', 'Ok');
    expect(await screen.findByText(KEEP_BEFORE)).toBeTruthy();
    expect(pressed('A1')).toEqual(['Ok']);
    expect(panel.saves()).toEqual([]);
    mark('A1', 'Falhou');
    await waitFor(() => expect(panel.marks).toEqual({ A1: 'falhou' }));
    expect(screen.queryByText(KEEP_BEFORE)).toBeNull();
    mark('A1', 'Bloqueado');
    mark('A1', 'Bloqueado');
    await waitFor(() => expect(panel.marks).toEqual({}));
    cleanup();
    panel.missingReason = 'O jogo já estava protegido.';
    await open();
    expect(screen.getByText('Sem resultado de antes: O jogo já estava protegido.')).toBeTruthy();
    expect(screen.queryByRole('group', { name: /^A1/ })).toBeNull();
  });

  it('anuncia a gravação para o leitor de tela', async () => {
    const first = holdFirstSave();
    await open();
    mark('1', 'Ok');
    const line = await screen.findByText('Salvando…');
    expect(line.getAttribute('role')).toBe('status');
    await first.finish(panel.progress());
    await waitFor(() => expect(line.textContent).toBe(SAVED));
  });
});
