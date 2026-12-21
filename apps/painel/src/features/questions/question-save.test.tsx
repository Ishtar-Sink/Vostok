import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { answered, documentOf, mockFetch, question, QuestionsHarness, reply, type MockCall, type MockRoute } from './questions-test-data';

const POST = 'POST /api/perguntas/SPEC-001/Q-01/responder';

beforeEach(() => {
  window.history.pushState(null, '', '/refinar/SPEC-001?pergunta=Q-01');
  document.head.innerHTML = '<meta name="vostok-token" content="t1">';
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  document.head.innerHTML = '';
});

const PENDING = documentOf([question({ id: 'Q-01' }), question({ id: 'Q-02' })]);
const SAVED = documentOf([answered('Q-01', 'B', { sha256: 'h2' }), question({ id: 'Q-02', sha256: 'h2' })], [], { sha256: 'h2' });

async function open(post: MockRoute | ((call: MockCall) => MockRoute) = { status: 200, json: SAVED }, doc = PENDING) {
  const calls = mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 200, json: doc }, [POST]: post });
  render(<QuestionsHarness />);
  await screen.findByRole('heading', { level: 1, name: 'Onde gravar?' });
  return calls;
}

const posts = (calls: MockCall[]) => calls.filter((call) => call.method === 'POST');
const option = (id: string) => screen.getByRole('button', { name: new RegExp(`^${id} ·`) });
const comment = () => screen.getByRole('textbox', { name: 'Comentário (opcional)' }) as HTMLTextAreaElement;

describe('gravação', () => {
  it('escolher uma opção grava na hora com o comentário digitado e o sha256 da pergunta', async () => {
    const calls = await open();
    await userEvent.type(comment(), 'Prefiro assim');
    await userEvent.click(option('B'));
    await waitFor(() => expect(posts(calls)).toHaveLength(1));
    expect(posts(calls)[0].body).toEqual({ opcao: 'B', comentario: 'Prefiro assim', sha256: 'h-spec' });
    expect(posts(calls)[0].headers['X-Vostok-Token']).toBe('t1');
  });

  it('o rodapé mostra Salvo às 19:30 e a origem painel depois de gravar', async () => {
    await open();
    await userEvent.click(option('B'));
    expect(await screen.findByText('Salvo às 19:30 · painel')).toBeTruthy();
    expect(option('B').getAttribute('aria-pressed')).toBe('true');
  });

  it('a resposta dada no chat aparece com a origem chat', async () => {
    await open(undefined, documentOf([answered('Q-01', 'A', { vigente: reply('A', { origem: 'chat' }) })]));
    expect(await screen.findByText('Salvo às 19:30 · chat')).toBeTruthy();
  });

  it('uma resposta por vez: a segunda escolha durante a gravação é ignorada', async () => {
    let release: () => void = () => undefined;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const calls = mockFetch({
      'GET /api/perguntas/SPEC-001': { status: 200, json: PENDING },
      [POST]: () => ({ status: 200, json: SAVED }),
    });
    const original = globalThis.fetch;
    vi.stubGlobal('fetch', vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'POST') await gate;
      return original(input, init);
    }));
    render(<QuestionsHarness />);
    await screen.findByRole('heading', { level: 1, name: 'Onde gravar?' });
    await userEvent.click(option('B'));
    await userEvent.click(option('A'));
    release();
    await waitFor(() => expect(screen.getByText('Salvo às 19:30 · painel')).toBeTruthy());
    expect(posts(calls)).toHaveLength(1);
  });

  it('o segundo envio usa o sha256 do último 200', async () => {
    const calls = await open();
    await userEvent.click(option('B'));
    await screen.findByText('Salvo às 19:30 · painel');
    await userEvent.click(option('A'));
    await waitFor(() => expect(posts(calls)).toHaveLength(2));
    expect(posts(calls)[1].body?.sha256).toBe('h2');
  });

  it('Outro sem texto não envia e mostra o erro', async () => {
    const calls = await open();
    await userEvent.keyboard('0');
    await userEvent.click(await screen.findByRole('button', { name: 'Salvar Outro' }));
    expect(posts(calls)).toHaveLength(0);
    expect(screen.getByText('Escreva a sua resposta: "Outro" não vale sem texto.')).toBeTruthy();
  });

  it('Outro com texto grava outro', async () => {
    const calls = await open();
    await userEvent.keyboard('0');
    await userEvent.type(await screen.findByRole('textbox', { name: 'Sua resposta (obrigatória)' }), 'Aviso na linha');
    await userEvent.click(screen.getByRole('button', { name: 'Salvar Outro' }));
    await waitFor(() => expect(posts(calls)).toHaveLength(1));
    expect(posts(calls)[0].body).toEqual({ outro: 'Aviso na linha', comentario: '', sha256: 'h-spec' });
  });

  it('comentário novo grava de novo a mesma opção', async () => {
    const answeredDoc = documentOf([answered('Q-01', 'A')]);
    const calls = await open(undefined, answeredDoc);
    expect(screen.queryByRole('button', { name: 'Salvar comentário' })).toBeNull();
    await userEvent.type(comment(), 'Mais um motivo');
    await userEvent.click(screen.getByRole('button', { name: 'Salvar comentário' }));
    await waitFor(() => expect(posts(calls)).toHaveLength(1));
    expect(posts(calls)[0].body).toEqual({ opcao: 'A', comentario: 'Mais um motivo', sha256: 'h-spec' });
  });

  it('em rever e em não se aplica não há o botão Salvar comentário', async () => {
    const calls = await open(undefined, documentOf([question({ id: 'Q-01', estado: 'rever', vigente: reply('A'), motivo: 'mudou' })]));
    await userEvent.type(comment(), 'Texto novo');
    expect(screen.queryByRole('button', { name: 'Salvar comentário' })).toBeNull();
    expect(posts(calls)).toHaveLength(0);
    cleanup();
    await open(undefined, documentOf([question({ id: 'Q-01', estado: 'nao_se_aplica', vigente: reply('A'), motivo: 'dispensada' })]));
    await userEvent.type(comment(), 'Texto novo');
    expect(screen.queryByRole('button', { name: 'Salvar comentário' })).toBeNull();
  });
});

describe('erros da gravação', () => {
  it('409 recarrega a leitura e mantém o texto digitado', async () => {
    const reloaded = documentOf([question({ id: 'Q-01', sha256: 'h-novo' })], [], { sha256: 'h-novo' });
    let reads = 0;
    const calls = mockFetch({
      'GET /api/perguntas/SPEC-001': () => ({ status: 200, json: reads++ === 0 ? PENDING : reloaded }),
      [POST]: { status: 409, text: 'mudou' },
    });
    render(<QuestionsHarness />);
    await screen.findByRole('heading', { level: 1, name: 'Onde gravar?' });
    await userEvent.type(comment(), 'Meu comentário');
    await userEvent.click(option('B'));
    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toContain('Recarreguei a lista e mantive o seu texto');
    expect(comment().value).toBe('Meu comentário');
    expect(calls.filter((call) => call.method === 'GET')).toHaveLength(2);
    await userEvent.click(option('A'));
    await waitFor(() => expect(posts(calls)).toHaveLength(2));
    expect(posts(calls)[1].body?.sha256).toBe('h-novo');
  });

  it('409 mantém o texto do Outro', async () => {
    mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 200, json: PENDING }, [POST]: { status: 409, text: 'mudou' } });
    render(<QuestionsHarness />);
    await screen.findByRole('heading', { level: 1, name: 'Onde gravar?' });
    await userEvent.keyboard('0');
    await userEvent.type(await screen.findByRole('textbox', { name: 'Sua resposta (obrigatória)' }), 'Aviso na linha');
    await userEvent.click(screen.getByRole('button', { name: 'Salvar Outro' }));
    await screen.findByRole('alert');
    expect((screen.getByRole('textbox', { name: 'Sua resposta (obrigatória)' }) as HTMLTextAreaElement).value).toBe('Aviso na linha');
  });

  it('400 mostra a mensagem do servidor e mantém o texto', async () => {
    await open({ status: 400, text: 'a opção Z não existe' });
    await userEvent.type(comment(), 'Meu texto');
    await userEvent.click(option('B'));
    expect((await screen.findByRole('alert')).textContent).toContain('a opção Z não existe');
    expect(comment().value).toBe('Meu texto');
  });

  it.each([
    [403, 'O painel recusou a gravação: recarregue a página.'],
    [404, 'Pergunta ou escopo não encontrado.'],
    [500, 'O painel não conseguiu gravar: tente de novo.'],
  ])('%i mostra a mensagem do código', async (status, message) => {
    await open({ status, text: 'x' });
    await userEvent.click(option('B'));
    expect(within(await screen.findByRole('alert')).getByText(message)).toBeTruthy();
  });

  it('sem rede mostra Sem conexão com o painel', async () => {
    await open();
    const original = globalThis.fetch;
    vi.stubGlobal('fetch', vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'POST') throw new TypeError('rede');
      return original(input, init);
    }));
    await userEvent.click(option('B'));
    expect(within(await screen.findByRole('alert')).getByText('Sem conexão com o painel.')).toBeTruthy();
  });

  it('a herdada responde pelo escopo aberto', async () => {
    window.history.pushState(null, '', '/refinar/SPEC-001?pergunta=PRJ-001%2FQ-01');
    const inherited = question({ id: 'PRJ-001/Q-01', escopo: 'PRJ-001', sha256: 'h-prj', titulo: 'Quem fecha?' });
    const calls = mockFetch({
      'GET /api/perguntas/SPEC-001': { status: 200, json: documentOf([question()], [inherited]) },
      'POST /api/perguntas/SPEC-001/PRJ-001/Q-01/responder': { status: 200, json: PENDING },
    });
    render(<QuestionsHarness />);
    await screen.findByRole('heading', { level: 1, name: 'Quem fecha?' });
    await userEvent.click(option('A'));
    await waitFor(() => expect(posts(calls)).toHaveLength(1));
    expect(posts(calls)[0].url).toBe('/api/perguntas/SPEC-001/PRJ-001/Q-01/responder');
    expect(posts(calls)[0].body?.sha256).toBe('h-prj');
  });
});
