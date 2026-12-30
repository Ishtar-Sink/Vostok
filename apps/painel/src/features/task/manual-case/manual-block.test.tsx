import axe from 'axe-core';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import type { EvidenceEntry, EvidenceNotes } from '../evidence-list/evidence-items';
import { ReviewViewer } from '../evidence-review/review-viewer';
import { heldDrafts } from './use-case-answers';

const REASON = 'O aparelho não desliga a internet.';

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

const onDecided = vi.fn();

/** O caso aberto na fila, com o andamento já lido. */
async function open(current = entry()) {
  const queue = { position: '1 de 1', onDecided };
  const view = render(<ReviewViewer spec="SPEC-001" task="TASK-02" taskStatus="awaiting_review" entries={[current]} current={current} onNavigate={vi.fn()} onClose={vi.fn()} queue={queue} />);
  await screen.findAllByText(/^Nenhum anexo/);
  return view;
}

const press = (key: string) => fireEvent.keyDown(screen.getByRole('heading', { name: 'Passos' }), { key });
const dialog = async (name: string) => within(await screen.findByRole('dialog', { name }));
const text = (box: Awaited<ReturnType<typeof dialog>>) => (box.getByRole('textbox') as HTMLTextAreaElement).value;

async function confirm(button: string, box: string) {
  fireEvent.click(action(button) as HTMLButtonElement);
  fireEvent.click((await dialog(box)).getByRole('button', { name: new RegExp(`^${button}`) }));
}

beforeEach(() => onDecided.mockClear());

describe('teste manual bloqueado', () => {
  it('o bloqueio pede o motivo de cada item', async () => {
    panel.marks = { '1': 'bloqueado', B1: 'bloqueado' };
    await open();
    expect(screen.getByText('Escreva o motivo do bloqueio dos itens 1, B1.')).toBeTruthy();
    expect(action('Bloquear')?.disabled).toBe(true);
    expect(field('1').labels?.[0].textContent).toBe('Motivo do bloqueio do item 1');
    write('1', 'Sem aparelho.');
    write('B1', '   ');
    expect(screen.getByText('Escreva o motivo do bloqueio do item B1.')).toBeTruthy();
    write('B1', REASON);
    expect(action('Bloquear')?.disabled).toBe(false);
    expect(screen.getByText('Itens 1, B1 bloqueados: o aceite não segue.')).toBeTruthy();
  });

  it('bloqueia com as marcas e o motivo já preenchido', async () => {
    panel.marks = { '1': 'ok', B1: 'bloqueado' };
    panel.notes = { B1: REASON };
    await open();
    await confirm('Bloquear', 'Bloquear o teste');
    await waitFor(() => expect(onDecided).toHaveBeenCalledWith('bloquear'));
    expect(panel.posts('bloquear')).toEqual([{ texto: REASON, sha256: 'h1', marcas: { '1': 'ok', B1: 'bloqueado' } }]);
    cleanup();
    panel.marks = { '1': 'bloqueado', B1: 'bloqueado' };
    panel.notes = { '1': 'Sem aparelho.', B1: REASON };
    await open();
    fireEvent.click(action('Bloquear') as HTMLButtonElement);
    expect(text(await dialog('Bloquear o teste'))).toBe(`1: Sem aparelho.; B1: ${REASON}`);
  });

  it('com item bloqueado não oferece aceitar nem recusar', async () => {
    panel.marks = { '1': 'ok', '2': 'ok', B1: 'bloqueado', B2: 'ok' };
    panel.notes = { B1: REASON };
    await open();
    expect(screen.getByText('Item B1 bloqueado: o aceite não segue.')).toBeTruthy();
    expect(action('Recusar')).toBeNull();
    expect(action('Aceitar')?.disabled).toBe(true);
    press('r');
    press('a');
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('com falha e bloqueio só a recusa segue', async () => {
    panel.marks = { '1': 'falhou', B1: 'bloqueado' };
    await open();
    expect(action('Bloquear')).toBeNull();
    expect(action('Aceitar')?.disabled).toBe(true);
    expect(screen.getByText('Item 1 falhou: só a recusa segue.')).toBeTruthy();
    fireEvent.click(action('Recusar') as HTMLButtonElement);
    const box = await dialog('Recusar a evidência');
    fireEvent.input(box.getByRole('textbox'), { target: { value: 'Fecha sozinho.' } });
    fireEvent.click(box.getByRole('button', { name: /^Recusar/ }));
    await waitFor(() => expect(panel.posts('recusar')).toEqual([{ texto: 'Fecha sozinho.', sha256: 'h1', marcas: { '1': 'falhou', B1: 'bloqueado' } }]));
  });

  it('o caso sem itens pode ser bloqueado sem marcas', async () => {
    await open(entry({ notes: { steps: ['Abrir o jogo.'] } }));
    expect(['Bloquear', 'Recusar', 'Aceitar'].map((name) => action(name)?.disabled)).toEqual([false, false, false]);
    fireEvent.click(action('Bloquear') as HTMLButtonElement);
    const box = await dialog('Bloquear o teste');
    fireEvent.click(box.getByRole('button', { name: /^Bloquear/ }));
    expect(box.getByRole('alert').textContent).toBe('Obrigatório');
    fireEvent.input(box.getByRole('textbox', { name: 'Motivo do bloqueio' }), { target: { value: 'Sem aparelho.' } });
    fireEvent.click(box.getByRole('button', { name: /^Bloquear/ }));
    await waitFor(() => expect(panel.posts('bloquear')).toEqual([{ texto: 'Sem aparelho.', sha256: 'h1' }]));
  });

  it('o caso só com Antes marcado é bloqueado sem marcas', async () => {
    panel.marks = { A1: 'ok' };
    await open(entry({ notes: { steps: ['Abrir o jogo.'], before: ['O jogo abre.'] } }));
    fireEvent.click(action('Bloquear') as HTMLButtonElement);
    const box = await dialog('Bloquear o teste');
    fireEvent.input(box.getByRole('textbox'), { target: { value: 'Sem aparelho.' } });
    fireEvent.click(box.getByRole('button', { name: /^Bloquear/ }));
    await waitFor(() => expect(panel.posts('bloquear')).toEqual([{ texto: 'Sem aparelho.', sha256: 'h1' }]));
  });

  it('o caso bloqueado mostra o motivo e oferece retirar o bloqueio', async () => {
    await open(entry({ status: 'bloqueada', reason: REASON }));
    const block = within(screen.getByRole('heading', { name: 'Bloqueio' }).parentElement as HTMLElement);
    expect(block.getByText(new RegExp(REASON))).toBeTruthy();
    expect(screen.getByText('Bloqueada')).toBeTruthy();
    expect(['Bloquear', 'Recusar', 'Aceitar'].map(action)).toEqual([null, null, null]);
    fireEvent.click(action('Retirar bloqueio') as HTMLButtonElement);
    const box = await dialog('Retirar a decisão');
    fireEvent.input(box.getByRole('textbox'), { target: { value: 'O aparelho chegou.' } });
    fireEvent.click(box.getByRole('button', { name: /^Retirar/ }));
    expect(await screen.findByText('Decisão retirada: o teste volta a esperar resultado.')).toBeTruthy();
    expect(panel.posts('retirar')).toEqual([{ texto: 'O aparelho chegou.', sha256: 'h0' }]);
  });
});

describe('aceite do teste manual', () => {
  it('aceita com os itens do Deve e das Bordas marcados', async () => {
    panel.marks = { '1': 'ok', '2': 'na' };
    await open();
    expect(screen.getByText('Marque os itens B1, B2 para aceitar.')).toBeTruthy();
    expect(action('Aceitar')?.disabled).toBe(true);
    mark('B1', 'Ok');
    mark('B2', 'Não se aplica');
    expect(action('Aceitar')?.disabled).toBe(false);
    await confirm('Aceitar', 'Aceitar a evidência');
    await waitFor(() => expect(panel.posts('aceitar')).toHaveLength(1));
    expect(panel.posts('aceitar')[0].marcas).toEqual({ '1': 'ok', '2': 'na', B1: 'ok', B2: 'na' });
  });

  it('a falha no Antes não impede o aceite', async () => {
    panel.marks = { A1: 'falhou', '1': 'ok', '2': 'ok', B1: 'ok', B2: 'ok' };
    await open();
    expect(action('Aceitar')?.disabled).toBe(false);
    expect(action('Recusar')?.disabled).toBe(false);
    expect(screen.queryByText(/só a recusa segue/)).toBeNull();
  });

  it('o caso que falta testar pode ser aceito sem anexo', async () => {
    await open(entry({ notes: { steps: ['Abrir o jogo.'], must: ['A fase abre.'] } }));
    expect(screen.getByText('Falta testar')).toBeTruthy();
    mark('1', 'Ok');
    await confirm('Aceitar', 'Aceitar a evidência');
    await waitFor(() => expect(panel.posts('aceitar')).toEqual([{ texto: '', sha256: 'h2', marcas: { '1': 'ok' } }]));
    expect(onDecided).toHaveBeenCalledWith('aceitar');
  });

  it('formata o código nos itens marcáveis', async () => {
    await open();
    const item = screen.getByRole('group', { name: '2. Tocar em Cadastro abre a tela.' }).closest('li') as HTMLElement;
    expect(item.querySelector('code')?.textContent).toBe('Cadastro');
    expect(item.textContent).not.toContain('`');
  });

  it('as marcas e as notas não têm falha de acessibilidade', async () => {
    panel.marks = { A1: 'ok', '1': 'falhou', B1: 'bloqueado' };
    panel.notes = { B1: REASON };
    const { container } = await open();
    expect(field('B1').value).toBe(REASON);
    const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(result.violations.map((violation) => violation.id)).toEqual([]);
  });
});
