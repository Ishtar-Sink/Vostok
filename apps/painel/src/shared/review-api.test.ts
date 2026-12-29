import { afterEach, describe, expect, it, vi } from 'vitest';
import { acceptEvidence, rejectEvidence, withdrawReview } from './review-api';

function stubFetch(status = 200, body = '') {
  const fetchMock = vi.fn().mockResolvedValue(new Response(body, { status }));
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

function sentBody(fetchMock: ReturnType<typeof stubFetch>): unknown {
  return JSON.parse((fetchMock.mock.calls[0][1] as RequestInit).body as string);
}

afterEach(() => vi.unstubAllGlobals());

describe('envio da conferência com marcas', () => {
  it('o aceite com marcas manda marcas no corpo com falhou por extenso', async () => {
    const fetchMock = stubFetch();
    await acceptEvidence('SPEC-001', 'TASK-01', 'EV-01', 'abc', 'ok', { '1': 'ok', '3': 'falhou' });
    expect(sentBody(fetchMock)).toEqual({ texto: 'ok', sha256: 'abc', marcas: { '1': 'ok', '3': 'falhou' } });
  });

  it('a recusa com marcas manda marcas no corpo', async () => {
    const fetchMock = stubFetch();
    await rejectEvidence('SPEC-001', 'TASK-01', 'EV-01', 'abc', 'quebrou', { '2': 'falhou' });
    expect(sentBody(fetchMock)).toEqual({ texto: 'quebrou', sha256: 'abc', marcas: { '2': 'falhou' } });
  });

  it('sem marcas o corpo continua só texto e sha256', async () => {
    const fetchMock = stubFetch();
    await acceptEvidence('SPEC-001', 'TASK-01', 'EV-01', 'abc', 'ok');
    expect(sentBody(fetchMock)).toEqual({ texto: 'ok', sha256: 'abc' });
    const empty = stubFetch();
    await rejectEvidence('SPEC-001', 'TASK-01', 'EV-01', 'abc', 'x', {});
    expect(sentBody(empty)).toEqual({ texto: 'x', sha256: 'abc' });
  });

  it('400 com marcas mostra a mensagem do servidor', async () => {
    stubFetch(400, 'item 4 não existe; nada foi registrado');
    const withMarks = await acceptEvidence('SPEC-001', 'TASK-01', 'EV-01', 'abc', '', { '4': 'ok' });
    expect(withMarks).toEqual({ ok: false, status: 400, message: 'item 4 não existe; nada foi registrado' });
    stubFetch(400, 'qualquer');
    const without = await rejectEvidence('SPEC-001', 'TASK-01', 'EV-01', 'abc', '');
    expect(without).toEqual({ ok: false, status: 400, message: 'Escreva o motivo.' });
  });

  it('retirar não manda marcas', async () => {
    const fetchMock = stubFetch();
    await withdrawReview('SPEC-001', 'TASK-01', 'EV-01', 'abc', 'motivo');
    expect(sentBody(fetchMock)).toEqual({ texto: 'motivo', sha256: 'abc' });
  });
});

describe('envio da conferência recusado por conflito', () => {
  it('o 409 guarda a mensagem do servidor', async () => {
    stubFetch(409, 'A spec SPEC-051 foi arquivada.\n');
    await expect(rejectEvidence('SPEC-051', 'TASK-01', 'EV-02', '631f2c29', 'motivo')).resolves.toEqual({
      ok: false,
      status: 409,
      message: 'A evidência mudou ou a tarefa não está em conferência: recarregue a página.',
      served: 'A spec SPEC-051 foi arquivada.',
    });
    stubFetch(409, '  ');
    await expect(acceptEvidence('SPEC-051', 'TASK-01', 'EV-02', '631f2c29', 'ok')).resolves.not.toHaveProperty('served');
  });
});
