import { afterEach, describe, expect, it, vi } from 'vitest';
import { acceptStory, rejectStory } from './story-decision-api';

const TARGET = { spec: 'SPEC-001', story: 'STO-01', version: 'v2' };

function answer(response: () => Promise<Response>) {
  const fetcher = vi.fn<(url: string, init: RequestInit) => Promise<Response>>(response);
  vi.stubGlobal('fetch', fetcher);
  return fetcher;
}
const answerWith = (body: string, status: number) => answer(() => Promise.resolve(new Response(body, { status })));
const sent = (fetcher: ReturnType<typeof answer>) => {
  const [url, init] = fetcher.mock.calls[0];
  return { url, method: init.method, body: JSON.parse(init.body as string) as unknown, headers: init.headers };
};

afterEach(() => { vi.unstubAllGlobals(); document.head.innerHTML = ''; });

describe('envio da decisão da história', () => {
  it('o aceite envia a versão com o token', async () => {
    document.head.innerHTML = '<meta name="vostok-token" content="segredo">';
    const fetcher = answerWith('{"id":"STO-01","released":["STO-02"]}', 200);
    expect(await acceptStory('SPEC-001', 'STO-01', 'v2')).toEqual({ ok: true, story: { id: 'STO-01', released: ['STO-02'] } });
    expect(sent(fetcher)).toEqual({
      url: '/api/specs/SPEC-001/historias/STO-01/aceitar',
      method: 'POST',
      body: { versao: 'v2' },
      headers: { 'Content-Type': 'application/json', 'X-Vostok-Token': 'segredo' },
    });
  });

  it('a recusa envia versão, motivo e tarefas', async () => {
    const fetcher = answerWith('{"id":"STO-01"}', 200);
    await rejectStory(TARGET, 'falta o total', ['TASK-02']);
    expect(sent(fetcher)).toMatchObject({ url: '/api/specs/SPEC-001/historias/STO-01/recusar', body: { versao: 'v2', motivo: 'falta o total', tarefas: ['TASK-02'] } });
  });

  it('o código e a mensagem voltam no resultado', async () => {
    for (const status of [400, 403, 404, 409, 500]) {
      answerWith(' a versão mudou \n', status);
      expect(await acceptStory('SPEC-001', 'STO-01', 'v2')).toEqual({ ok: false, status, message: 'a versão mudou' });
    }
  });

  it('sem resposta vira status zero', async () => {
    answer(() => Promise.reject(new TypeError('Failed to fetch')));
    expect(await rejectStory(TARGET, 'falta o total', ['TASK-02'])).toEqual({ ok: false, status: 0, message: '' });
  });

  it('resposta 200 ilegível vira falha', async () => {
    answerWith('<html>', 200);
    expect(await acceptStory('SPEC-001', 'STO-01', 'v2')).toEqual({ ok: false, status: 500, message: 'A resposta do painel não pôde ser lida.' });
  });
});
