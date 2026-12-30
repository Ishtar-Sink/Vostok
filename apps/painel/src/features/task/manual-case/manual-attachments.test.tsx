import axe from 'axe-core';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import type { EvidenceEntry, EvidenceNotes } from '../evidence-list/evidence-items';
import { ReviewViewer } from '../evidence-review/review-viewer';

const NOTES: EvidenceNotes = { steps: ['Abrir o jogo.'], before: ['O jogo abre.'] };
const LIMIT = "'foto.png' passa do limite de 1 MB por anexo (evidence_attachment_max_mb); nada foi gravado";
const TYPES = "tipo de anexo não aceito: 'pagina.html'; use png, jpg, mp4 ou log; nada foi gravado";
const BASE = '/api/tarefas/SPEC-001/TASK-02/evidencias/EV-01';

interface Call {
  url: string;
  init?: RequestInit;
}
type Answer = (call: Call) => Promise<Response> | Response | undefined;

/** Servidor em memória: guarda os anexos por etapa, numera e troca o hash a cada gravação. */
class Panel {
  calls: Call[] = [];
  files: { etapa: string; arquivo: string }[] = [];
  notices: string[] = [];
  version = 1;
  /** Resposta própria do teste, no lugar da normal. */
  answer: Answer = () => undefined;

  progress(notices: string[] = []) {
    const anexos = this.files.map((file) => ({ ...file, origem: 'usuario', antigo: false, presente: true, caminho: `x/${file.etapa}/${file.arquivo}` }));
    return new Response(JSON.stringify({ id: 'EV-01', arquivo: 'jogo.md', sha256: `h${this.version}`, marcas: {}, notas: {}, motivo_sem_antes: '', anexos, avisos: notices }));
  }

  receive(url: string) {
    const query = new URL(url, 'http://painel').searchParams;
    const etapa = query.get('etapa') ?? '';
    const number = this.files.filter((file) => file.etapa === etapa).length + 1;
    this.files.push({ etapa, arquivo: `${String(number).padStart(2, '0')}-${query.get('nome')}` });
  }

  handle = (url: string, init?: RequestInit): Promise<Response> => {
    const call = { url, init };
    this.calls.push(call);
    const own = this.answer(call);
    if (own) return Promise.resolve(own);
    if (init?.method !== 'POST') return Promise.resolve(this.progress());
    if (url.endsWith('/anexos/remover')) {
      const { etapa, arquivo } = JSON.parse(String(init.body)) as { etapa: string; arquivo: string };
      this.files = this.files.filter((file) => file.etapa !== etapa || file.arquivo !== arquivo);
    } else if (url.includes('/anexos?')) this.receive(url);
    this.version += 1;
    return Promise.resolve(this.progress(this.notices));
  };

  posts = () => this.calls.filter(({ init }) => init?.method === 'POST');
  uploads = () => this.posts().filter(({ url }) => url.includes('/anexos?'));
}

let panel: Panel;

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  HTMLDialogElement.prototype.showModal = vi.fn(function (this: HTMLDialogElement) {
    this.setAttribute('open', '');
  });
  HTMLDialogElement.prototype.close = vi.fn(function (this: HTMLDialogElement) {
    this.removeAttribute('open');
  });
});

beforeEach(() => {
  panel = new Panel();
  vi.stubGlobal('fetch', vi.fn(panel.handle));
});

afterEach(() => {
  cleanup();
  document.head.innerHTML = '';
  vi.unstubAllGlobals();
});

type Status = NonNullable<EvidenceEntry['review']>['status'];

function entry({ notes = NOTES, status = 'a conferir' as Status, reason = '', id = 'EV-01', sha256 = 'h0' } = {}): EvidenceEntry {
  const name = id === 'EV-01' ? 'jogo.md' : 'outro.md';
  return { name, id, title: `Teste ${id}`, kind: 'manual', kindLabel: 'Manual', category: 'a-conferir', notes, review: { id, name, kind: 'manual', status, reason, sha256 } };
}

function viewer(current: EvidenceEntry, taskStatus = 'executed') {
  return <ReviewViewer spec="SPEC-001" task="TASK-02" taskStatus={taskStatus} entries={[current]} current={current} onNavigate={vi.fn()} onClose={vi.fn()} />;
}

const file = (name: string) => new File([`conteúdo de ${name}`], name);
const column = (name: string) => within(screen.getByRole('region', { name }));
const names = (name: string) => column(name).queryAllByRole('heading', { level: 4 }).map((item) => item.textContent);
const area = () => screen.findByRole('button', { name: /^Anexar/ });
const drop = async (...files: File[]) => fireEvent.drop(await area(), { dataTransfer: { files } });
const removeButton = (name: string) => screen.findByRole('button', { name: `Remover ${name}` });

/** Resposta que só chega quando o teste chama `finish`. */
function held() {
  let finish: (response: Response) => void = () => undefined;
  const response = new Promise<Response>((resolve) => (finish = resolve));
  return { response, finish: (value: Response) => act(async () => finish(value)) };
}

async function confirmRemoval(name: string) {
  fireEvent.click(await removeButton(name));
  fireEvent.click(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Remover' }));
}

describe('envio de anexos', () => {
  it('envia pelo botão e mostra o anexo em sequência', async () => {
    panel.files = [{ etapa: 'depois', arquivo: '01-antiga.png' }];
    const { container } = render(viewer(entry()));
    await area();
    const input = container.querySelector('input[type="file"]') as HTMLInputElement;
    fireEvent.change(input, { target: { files: [file('foto.png')] } });
    await waitFor(() => expect(names('Depois da mudança')).toEqual(['01-antiga.png', '02-foto.png']));
    expect(names('Antes da mudança')).toEqual([]);
  });

  it('envia os arquivos soltos um por vez e na ordem', async () => {
    const first = held();
    panel.answer = ({ url }) => (url.includes('a.png') ? first.response : undefined);
    render(viewer(entry()));
    await drop(file('a.png'), file('b.png'));
    await waitFor(() => expect(panel.uploads()).toHaveLength(1));
    expect(panel.uploads()[0].url).toContain('nome=a.png');
    panel.receive('/anexos?etapa=depois&nome=a.png');
    await first.finish(panel.progress());
    await waitFor(() => expect(names('Depois da mudança')).toEqual(['01-a.png', '02-b.png']));
    expect(panel.uploads().map(({ url }) => new URL(url, 'http://painel').searchParams.get('nome'))).toEqual(['a.png', 'b.png']);
  });

  it('envia o arquivo colado para a etapa escolhida', async () => {
    render(viewer(entry(), 'approved'));
    expect((await area()).textContent).toBe('Anexar em Antes');
    fireEvent.click(screen.getByRole('radio', { name: 'Depois' }));
    expect((await area()).textContent).toBe('Anexar em Depois');
    fireEvent.click(screen.getByRole('radio', { name: 'Antes' }));
    const paste = new Event('paste');
    Object.defineProperty(paste, 'clipboardData', { value: { files: [file('colada.png')] } });
    fireEvent(document, paste);
    await waitFor(() => expect(names('Antes da mudança')).toEqual(['01-colada.png']));
    expect(panel.uploads()).toHaveLength(1);
    expect(panel.uploads()[0].url).toContain('etapa=antes');
  });

  it('manda o nome codificado com o arquivo cru e o token', async () => {
    document.head.innerHTML = '<meta name="vostok-token" content="segredo">';
    const sent = file('foto & ação#1.png');
    render(viewer(entry()));
    await drop(sent);
    await waitFor(() => expect(panel.uploads()).toHaveLength(1));
    const [{ url, init }] = panel.uploads();
    expect(url).toBe(`${BASE}/anexos?nome=foto%20%26%20a%C3%A7%C3%A3o%231.png&etapa=depois`);
    expect(init?.body).toBe(sent);
    expect((init?.headers as Record<string, string>)['X-Vostok-Token']).toBe('segredo');
  });

  it('mostra o motivo do servidor quando o arquivo passa do limite', async () => {
    panel.answer = ({ url }) => (url.includes('/anexos?') ? new Response(LIMIT, { status: 413 }) : undefined);
    render(viewer(entry()));
    await drop(file('foto.png'));
    expect((await screen.findByRole('alert')).textContent).toBe(LIMIT);
    expect(names('Depois da mudança')).toEqual([]);
  });

  it('mostra os tipos aceitos quando o servidor recusa um html', async () => {
    panel.answer = ({ url }) => (url.includes('/anexos?') ? new Response(TYPES, { status: 415 }) : undefined);
    render(viewer(entry()));
    await drop(file('pagina.html'));
    expect((await screen.findByRole('alert')).textContent).toBe(TYPES);
    expect(panel.uploads()).toHaveLength(1);
  });

  it('recusa um arquivo e segue com os outros da fila', async () => {
    panel.answer = ({ url }) => {
      if (url.includes('pagina.html')) return new Response(TYPES, { status: 415 });
      return url.includes('vazio.png') ? new Response('', { status: 500 }) : undefined;
    };
    render(viewer(entry()));
    await drop(file('pagina.html'), file('vazio.png'), file('boa.png'));
    await waitFor(() => expect(names('Depois da mudança')).toEqual(['01-boa.png']));
    expect((await screen.findByRole('alert')).textContent).toBe(`${TYPES}; Erro 500.`);
    expect(screen.getByText('1 arquivo anexado.')).toBeTruthy();
    await drop(file('outra.png'));
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
    await waitFor(() => expect(names('Depois da mudança')).toEqual(['01-boa.png', '02-outra.png']));
  });

  it('anuncia o envio e o resultado para o leitor de tela', async () => {
    const first = held();
    panel.files = [{ etapa: 'antes', arquivo: '01-velha.png' }];
    panel.answer = ({ url }) => (url.includes('nome=foto.png') ? first.response : undefined);
    render(viewer(entry()));
    await drop(file('foto.png'), file('fim.png'));
    const line = await screen.findByText('Enviando foto.png (1 de 2)…');
    expect(line.getAttribute('role')).toBe('status');
    expect(((await removeButton('01-velha.png')) as HTMLButtonElement).disabled).toBe(true);
    panel.receive('/anexos?etapa=depois&nome=foto.png');
    await first.finish(panel.progress());
    await waitFor(() => expect(line.textContent).toBe('2 arquivos anexados.'));
    expect(((await removeButton('01-velha.png')) as HTMLButtonElement).disabled).toBe(false);
  });
});

describe('remoção de anexos', () => {
  beforeEach(() => {
    panel.files = [{ etapa: 'depois', arquivo: '01-foto.png' }];
  });

  it('remove o anexo depois de confirmar e leva o foco para a situação', async () => {
    render(viewer(entry()));
    await confirmRemoval('01-foto.png');
    await waitFor(() => expect(names('Depois da mudança')).toEqual([]));
    const [{ url, init }] = panel.posts();
    expect(url).toBe(`${BASE}/anexos/remover`);
    expect(JSON.parse(String(init?.body))).toEqual({ etapa: 'depois', arquivo: '01-foto.png' });
    const line = screen.getByText('01-foto.png removido.');
    await waitFor(() => expect(document.activeElement).toBe(line));
  });

  it('a remoção recusada mostra o motivo e não perde o foco', async () => {
    panel.answer = ({ url }) => (url.endsWith('/remover') ? new Response('a evidência já foi decidida', { status: 409 }) : undefined);
    render(viewer(entry()));
    await confirmRemoval('01-foto.png');
    expect((await screen.findByRole('alert')).textContent).toBe('a evidência já foi decidida');
    expect(names('Depois da mudança')).toEqual(['01-foto.png']);
    await waitFor(() => expect((document.activeElement as HTMLElement).getAttribute('role')).toBe('status'));
  });

  it('cancelar a remoção não chama o servidor', async () => {
    const current = entry();
    const onNavigate = vi.fn();
    render(<ReviewViewer spec="SPEC-001" task="TASK-02" taskStatus="executed" entries={[current, entry({ id: 'EV-02' })]} current={current} onNavigate={onNavigate} onClose={vi.fn()} />);
    fireEvent.click(await removeButton('01-foto.png'));
    const dialog = screen.getByRole('alertdialog');
    fireEvent.keyDown(dialog, { key: 'ArrowRight' });
    expect(onNavigate).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancelar' }));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(panel.posts()).toEqual([]);
    expect(names('Depois da mudança')).toEqual(['01-foto.png']);
  });

  it('não oferece envio nem remoção depois da decisão', async () => {
    const locked = [entry({ status: 'conferida' }), entry({ status: 'recusada' }), entry({ status: 'bloqueada', reason: 'sem aparelho' })];
    for (const current of locked) {
      render(viewer(current));
      expect(await screen.findByRole('heading', { name: '01-foto.png' })).toBeTruthy();
      expect(screen.queryByRole('button', { name: /^(Anexar|Remover)/ })).toBeNull();
      cleanup();
    }
    render(viewer(entry({ status: 'falta testar' })));
    expect(await removeButton('01-foto.png')).toBeTruthy();
    expect(await area()).toBeTruthy();
  });

  it('não oferece envio nem remoção na tarefa concluída', async () => {
    for (const status of ['done', 'cancelled']) {
      render(viewer(entry(), status));
      expect(await screen.findByRole('heading', { name: '01-foto.png' })).toBeTruthy();
      expect(screen.queryByRole('button', { name: /^(Anexar|Remover)/ })).toBeNull();
      cleanup();
    }
  });
});

describe('estado do caso', () => {
  it('aceita com o hash devolvido pelo último envio', async () => {
    render(viewer(entry()));
    await drop(file('foto.png'));
    await waitFor(() => expect(names('Depois da mudança')).toEqual(['01-foto.png']));
    fireEvent.click(screen.getByRole('button', { name: 'Aceitar' }));
    fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Aceitar' }));
    await waitFor(() => expect(panel.posts().some(({ url }) => url.endsWith('/aceitar'))).toBe(true));
    const accepted = panel.posts().find(({ url }) => url.endsWith('/aceitar'));
    expect(JSON.parse(String(accepted?.init?.body)).sha256).toBe('h2');
  });

  it('mantém os avisos do servidor até trocar de caso', async () => {
    panel.notices = ['O resultado anterior foi guardado como rodada.'];
    const { rerender } = render(viewer(entry()));
    await drop(file('a.png'), file('b.png'));
    await waitFor(() => expect(names('Depois da mudança')).toHaveLength(2));
    const reads = panel.calls.length;
    rerender(viewer(entry({ sha256: 'h9' })));
    await waitFor(() => expect(panel.calls.length).toBeGreaterThan(reads));
    expect(screen.getAllByText('O resultado anterior foi guardado como rodada.')).toHaveLength(1);
    rerender(viewer(entry({ id: 'EV-02' })));
    expect(screen.queryByText('O resultado anterior foi guardado como rodada.')).toBeNull();
    expect(screen.queryByText('02-b.png')).toBeNull();
    await area();
  });

  it('avisa a falta de conexão e deixa tentar de novo', async () => {
    panel.answer = () => Promise.reject(new TypeError('sem rede'));
    render(viewer(entry()));
    const failure = within(await screen.findByRole('alert'));
    expect(failure.getByText('Não foi possível ler os anexos')).toBeTruthy();
    expect(failure.getByText('Sem conexão com o painel.')).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Passos' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Aceitar' })).toBeNull();
    panel.answer = () => undefined;
    fireEvent.click(failure.getByRole('button', { name: 'Tentar de novo' }));
    expect(await area()).toBeTruthy();
    expect(screen.queryByRole('alert')).toBeNull();
    expect(screen.getByRole('button', { name: 'Aceitar' })).toBeTruthy();
  });

  it('mantém os anexos na tela quando a releitura falha', async () => {
    panel.files = [{ etapa: 'depois', arquivo: '01-foto.png' }];
    const { rerender } = render(viewer(entry()));
    await area();
    panel.answer = () => new Response('', { status: 500 });
    rerender(viewer(entry({ sha256: 'h9' })));
    const failure = within(await screen.findByRole('alert'));
    expect(failure.getByText('Erro 500.')).toBeTruthy();
    expect(names('Depois da mudança')).toEqual(['01-foto.png']);
    panel.answer = () => undefined;
    fireEvent.click(failure.getByRole('button', { name: 'Tentar de novo' }));
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
    expect(names('Depois da mudança')).toEqual(['01-foto.png']);
  });

  it('o atalho apertado antes da leitura não abre a decisão depois', async () => {
    const reading = held();
    panel.answer = ({ init }) => (init?.method === 'POST' ? undefined : reading.response);
    const current = entry();
    render(<ReviewViewer spec="SPEC-001" task="TASK-02" taskStatus="executed" entries={[current]} current={current} onNavigate={vi.fn()} onClose={vi.fn()} queue={{ position: '1 de 1', onDecided: vi.fn() }} />);
    fireEvent.keyDown(screen.getByRole('heading', { name: 'Passos' }), { key: 'r' });
    await reading.finish(panel.progress());
    await area();
    expect(screen.queryByRole('dialog')).toBeNull();
    fireEvent.keyDown(screen.getByRole('heading', { name: 'Passos' }), { key: 'r' });
    expect(await screen.findByRole('dialog')).toBeTruthy();
  });

  it('descarta a leitura antiga que chega depois do envio', async () => {
    const { rerender } = render(viewer(entry()));
    await area();
    const late = held();
    const old = panel.progress();
    let waiting = true;
    panel.answer = ({ init }) => {
      if (init?.method === 'POST' || !waiting) return undefined;
      waiting = false;
      return late.response;
    };
    rerender(viewer(entry({ sha256: 'h9' })));
    await waitFor(() => expect(waiting).toBe(false));
    await drop(file('foto.png'));
    await waitFor(() => expect(names('Depois da mudança')).toEqual(['01-foto.png']));
    await late.finish(old);
    expect(names('Depois da mudança')).toEqual(['01-foto.png']);
  });

  it('a área de anexos não tem falha de acessibilidade', async () => {
    panel.files = [{ etapa: 'antes', arquivo: '01-foto.png' }, { etapa: 'depois', arquivo: '01-saida.log' }, { etapa: 'depois', arquivo: '02-saida.log' }];
    const { container } = render(viewer(entry()));
    await area();
    await waitFor(() => expect(screen.getAllByRole('button', { name: /^Copiar/ })).toHaveLength(2));
    const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(result.violations.map((violation) => violation.id)).toEqual([]);
  });
});
