import { afterEach, describe, expect, it, vi } from 'vitest';
import { saveAllSettings } from '../../shared/api';
import { SETTINGS_FIXTURE } from './settings-fixture';

describe('saveAllSettings', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    document.head.innerHTML = '';
  });

  function stubFetch(response: Response | Error) {
    const fake = vi.fn(() => (response instanceof Error ? Promise.reject(response) : Promise.resolve(response)));
    vi.stubGlobal('fetch', fake);
    return fake;
  }

  const json = (body: unknown, status: number) => new Response(JSON.stringify(body), { status });

  it('salva com o token da página, os valores e o sha256 dos arquivos', async () => {
    document.head.innerHTML = '<meta name="vostok-token" content="abc123">';
    const fake = stubFetch(json(SETTINGS_FIXTURE, 200));
    await saveAllSettings({ 'autonomy.yml': 'lido' }, { 'autonomy.max_decisions': 5 });
    expect(fake).toHaveBeenCalledWith('/api/configuracoes', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-Vostok-Token': 'abc123' },
      body: '{"arquivos":{"autonomy.yml":"lido"},"valores":{"autonomy.max_decisions":5}}',
    });
  });

  it('devolve as configurações novas no 200', async () => {
    stubFetch(json(SETTINGS_FIXTURE, 200));
    await expect(saveAllSettings({}, {})).resolves.toEqual({ ok: true, data: SETTINGS_FIXTURE });
  });

  it('devolve o arquivo que mudou no 409', async () => {
    stubFetch(json({ arquivo: 'tasks.yml' }, 409));
    await expect(saveAllSettings({}, {})).resolves.toEqual({ ok: false, status: 409, arquivo: 'tasks.yml' });
  });

  it('devolve os erros por chave no 422', async () => {
    const erros = { 'autonomy.max_decisions': 'o valor deve ser um número inteiro de 0 em diante' };
    stubFetch(json({ erros }, 422));
    await expect(saveAllSettings({}, {})).resolves.toEqual({ ok: false, status: 422, erros });
  });

  it('explica o 403 do painel aberto sem o token', async () => {
    stubFetch(new Response('', { status: 403 }));
    await expect(saveAllSettings({}, {})).resolves.toEqual({
      ok: false,
      status: 403,
      message: 'O painel recusou a gravação: abra o painel pelo vostok painel e recarregue a página.',
    });
  });

  it('avisa quando o painel não responde', async () => {
    stubFetch(new Error('offline'));
    await expect(saveAllSettings({}, {})).resolves.toEqual({ ok: false, status: 0, message: 'Sem conexão com o painel.' });
  });
});
