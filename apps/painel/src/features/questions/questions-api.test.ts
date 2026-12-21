import { act, cleanup, renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { answerQuestion, useQuestions } from './questions-api';
import { answered, documentOf, mockFetch, question } from './questions-test-data';

beforeEach(() => {
  document.head.innerHTML = '<meta name="vostok-token" content="t1">';
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  document.head.innerHTML = '';
});

const DOC = documentOf([question()]);

describe('useQuestions', () => {
  it('useQuestions lê o documento do escopo', async () => {
    mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 200, json: DOC } });
    const { result } = renderHook(() => useQuestions('SPEC-001', 0));
    expect(result.current.state).toBe('loading');
    await waitFor(() => expect(result.current.state).toBe('ready'));
    expect(result.current.document?.perguntas[0].titulo).toBe('Onde gravar?');
  });

  it('useQuestions aceita o documento sem arquivo, com sha256 vazio e nenhuma pergunta', async () => {
    mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 200, json: documentOf([], [], { sha256: '' }) } });
    const { result } = renderHook(() => useQuestions('SPEC-001', 0));
    await waitFor(() => expect(result.current.state).toBe('ready'));
    expect(result.current.document?.sha256).toBe('');
    expect(result.current.document?.perguntas).toEqual([]);
  });

  it('useQuestions devolve não encontrado em 404', async () => {
    mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 404, text: 'sem' } });
    const { result } = renderHook(() => useQuestions('SPEC-001', 0));
    await waitFor(() => expect(result.current.state).toBe('notfound'));
  });

  it('useQuestions devolve erro em 500', async () => {
    mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 500, text: 'disco' } });
    const { result } = renderHook(() => useQuestions('SPEC-001', 0));
    await waitFor(() => expect(result.current.state).toBe('error'));
    expect(result.current.message).toBe('Erro 500.');
  });

  it('reload busca de novo e troca o documento', async () => {
    let current = DOC;
    const calls = mockFetch({ 'GET /api/perguntas/SPEC-001': () => ({ status: 200, json: current }) });
    const { result } = renderHook(() => useQuestions('SPEC-001', 0));
    await waitFor(() => expect(result.current.state).toBe('ready'));
    current = documentOf([answered('Q-01', 'A')]);
    await act(async () => {
      await result.current.reload();
    });
    expect(calls).toHaveLength(2);
    expect(result.current.document?.perguntas[0].estado).toBe('respondida');
  });

  it('busca de novo a cada version, mantendo o documento enquanto espera', async () => {
    const calls = mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 200, json: DOC } });
    const { result, rerender } = renderHook(({ version }) => useQuestions('SPEC-001', version), { initialProps: { version: 0 } });
    await waitFor(() => expect(result.current.state).toBe('ready'));
    rerender({ version: 1 });
    expect(result.current.state).toBe('ready');
    await waitFor(() => expect(calls).toHaveLength(2));
  });
});

describe('answerQuestion', () => {
  const URL = '/api/perguntas/SPEC-001/Q-01/responder';

  it('answerQuestion manda opcao, comentario e sha256 com o token da sessão', async () => {
    const calls = mockFetch({ [`POST ${URL}`]: { status: 200, json: DOC } });
    await answerQuestion('SPEC-001', 'Q-01', { opcao: 'B' }, 'por que sim', 'h-spec');
    expect(calls[0].url).toBe(URL);
    expect(calls[0].method).toBe('POST');
    expect(calls[0].headers['X-Vostok-Token']).toBe('t1');
    expect(calls[0].body).toEqual({ opcao: 'B', comentario: 'por que sim', sha256: 'h-spec' });
  });

  it('answerQuestion manda recomendada true', async () => {
    const calls = mockFetch({ [`POST ${URL}`]: { status: 200, json: DOC } });
    await answerQuestion('SPEC-001', 'Q-01', { recomendada: true }, '', 'h');
    expect(calls[0].body).toEqual({ recomendada: true, comentario: '', sha256: 'h' });
  });

  it('answerQuestion manda outro com o texto', async () => {
    const calls = mockFetch({ [`POST ${URL}`]: { status: 200, json: DOC } });
    await answerQuestion('SPEC-001', 'Q-01', { outro: 'Aviso na linha' }, '', 'h');
    expect(calls[0].body).toEqual({ outro: 'Aviso na linha', comentario: '', sha256: 'h' });
  });

  it('answerQuestion de pergunta herdada usa o projeto como segmento do caminho', async () => {
    const calls = mockFetch({ 'POST /api/perguntas/SPEC-001/PRJ-001/Q-01/responder': { status: 200, json: DOC } });
    const result = await answerQuestion('SPEC-001', 'PRJ-001/Q-01', { opcao: 'A' }, '', 'h-prj');
    expect(result.ok).toBe(true);
    expect(calls[0].url).not.toContain('%2F');
  });

  it('answerQuestion devolve o documento do 200', async () => {
    const next = documentOf([answered('Q-01', 'B')]);
    mockFetch({ [`POST ${URL}`]: { status: 200, json: next } });
    const result = await answerQuestion('SPEC-001', 'Q-01', { opcao: 'B' }, '', 'h');
    expect(result).toEqual({ ok: true, document: next });
  });

  const failure = async (status: number, text = '') => {
    mockFetch({ [`POST ${URL}`]: { status, text } });
    return answerQuestion('SPEC-001', 'Q-01', { opcao: 'B' }, '', 'h');
  };

  it('400 mostra o texto do servidor', async () => {
    expect(await failure(400, ' a opção Z não existe \n')).toEqual({ ok: false, status: 400, message: 'a opção Z não existe' });
  });

  it('400 sem texto mostra Resposta inválida', async () => {
    expect(await failure(400, '')).toEqual({ ok: false, status: 400, message: 'Resposta inválida.' });
  });

  it('403 manda recarregar a página', async () => {
    expect(await failure(403, 'token')).toEqual({ ok: false, status: 403, message: 'O painel recusou a gravação: recarregue a página.' });
  });

  it('404 diz que a pergunta não existe', async () => {
    expect(await failure(404, 'x')).toEqual({ ok: false, status: 404, message: 'Pergunta ou escopo não encontrado.' });
  });

  it('409 devolve a mensagem de recarga', async () => {
    const result = await failure(409, 'mudou');
    expect(result).toMatchObject({ ok: false, status: 409 });
    expect(result.ok === false && result.message).toBe(
      'As perguntas mudaram depois de abertas, talvez por uma resposta no chat. Recarreguei a lista e mantive o seu texto: escolha de novo.',
    );
  });

  it('500 pede para tentar de novo', async () => {
    expect(await failure(500, 'disco')).toEqual({ ok: false, status: 500, message: 'O painel não conseguiu gravar: tente de novo.' });
  });

  it('sem rede devolve Sem conexão com o painel', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => Promise.reject(new TypeError('rede'))));
    expect(await answerQuestion('SPEC-001', 'Q-01', { opcao: 'B' }, '', 'h')).toEqual({ ok: false, status: 0, message: 'Sem conexão com o painel.' });
  });
});
