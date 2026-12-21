import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { answered, documentOf, mockFetch, question, QuestionsHarness } from './questions-test-data';

beforeEach(() => {
  window.history.pushState(null, '', '/refinar/SPEC-001?pergunta=Q-02');
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const DOC = documentOf([
  question({ id: 'Q-01', titulo: 'Primeira' }),
  question({ id: 'Q-02', titulo: 'Segunda' }),
  question({ id: 'Q-03', titulo: 'Terceira' }),
  question({ id: 'Q-04', titulo: 'Bloqueada', estado: 'bloqueada', motivo: 'espera', depende: { pergunta: 'Q-01' } }),
]);
const NEXT = documentOf([question({ id: 'Q-01' }), answered('Q-02', 'B'), question({ id: 'Q-03' })]);

async function open(view = 'Q-02') {
  window.history.pushState(null, '', `/refinar/SPEC-001?pergunta=${view}`);
  const calls = mockFetch({
    'GET /api/perguntas/SPEC-001': { status: 200, json: DOC },
    'POST /api/perguntas/SPEC-001/Q-02/responder': { status: 200, json: NEXT },
  });
  render(<QuestionsHarness />);
  await screen.findByRole('heading', { level: 1, name: view === 'Q-04' ? 'Bloqueada' : 'Segunda' });
  return calls;
}

const posts = (calls: Awaited<ReturnType<typeof open>>) => calls.filter((call) => call.method === 'POST');

describe('atalhos da pergunta', () => {
  it('1 a 5 escolhem a opção pela posição', async () => {
    const calls = await open();
    await userEvent.keyboard('2');
    await waitFor(() => expect(posts(calls)).toHaveLength(1));
    expect(posts(calls)[0].body).toEqual({ opcao: 'B', comentario: '', sha256: 'h-spec' });
  });

  it('uma tecla sem a opção correspondente não grava', async () => {
    const calls = await open();
    await userEvent.keyboard('5');
    expect(posts(calls)).toHaveLength(0);
  });

  it('0 abre o Outro e põe o foco no texto', async () => {
    await open();
    await userEvent.keyboard('0');
    const field = await screen.findByRole('textbox', { name: 'Sua resposta (obrigatória)' });
    await waitFor(() => expect(document.activeElement).toBe(field));
  });

  it('R grava a recomendação', async () => {
    const calls = await open();
    await userEvent.keyboard('r');
    await waitFor(() => expect(posts(calls)).toHaveLength(1));
    expect(posts(calls)[0].body).toEqual({ recomendada: true, comentario: '', sha256: 'h-spec' });
  });

  it('Ctrl+Enter vai para a próxima pergunta', async () => {
    await open();
    await userEvent.keyboard('{Control>}{Enter}{/Control}');
    expect(window.location.search).toBe('?pergunta=Q-03');
    expect(await screen.findByRole('heading', { level: 1, name: 'Terceira' })).toBeTruthy();
  });

  it('Cmd+Enter vai para a próxima pergunta', async () => {
    await open();
    await userEvent.keyboard('{Meta>}{Enter}{/Meta}');
    expect(window.location.search).toBe('?pergunta=Q-03');
  });

  it('Alt+← volta para a anterior', async () => {
    await open();
    await userEvent.keyboard('{Alt>}{ArrowLeft}{/Alt}');
    expect(window.location.search).toBe('?pergunta=Q-01');
  });

  it('no campo de comentário 2, 0, R, Ctrl+Enter e Alt+← não fazem ação', async () => {
    const calls = await open();
    await userEvent.click(screen.getByRole('textbox', { name: 'Comentário (opcional)' }));
    await userEvent.keyboard('2');
    await userEvent.keyboard('0');
    await userEvent.keyboard('r');
    await userEvent.keyboard('{Control>}{Enter}{/Control}');
    await userEvent.keyboard('{Alt>}{ArrowLeft}{/Alt}');
    expect(posts(calls)).toHaveLength(0);
    expect(window.location.search).toBe('?pergunta=Q-02');
  });

  it('no campo de texto os dígitos e a letra R entram no texto', async () => {
    await open();
    const field = screen.getByRole('textbox', { name: 'Comentário (opcional)' });
    await userEvent.click(field);
    await userEvent.keyboard('2 0 R');
    expect((field as HTMLTextAreaElement).value).toBe('2 0 R');
  });

  it('com a opção da lista focada os atalhos seguem valendo', async () => {
    const calls = await open();
    screen.getByRole('button', { name: /^A · Arquivo/ }).focus();
    await userEvent.keyboard('1');
    await waitFor(() => expect(posts(calls)).toHaveLength(1));
    expect(posts(calls)[0].body?.opcao).toBe('A');
  });

  it('pergunta bloqueada ignora 1, 0 e R', async () => {
    const calls = await open('Q-04');
    await userEvent.keyboard('1');
    await userEvent.keyboard('0');
    await userEvent.keyboard('r');
    expect(posts(calls)).toHaveLength(0);
    expect(screen.queryByRole('textbox', { name: 'Sua resposta (obrigatória)' })).toBeNull();
  });

  it('com um diálogo aberto os atalhos ficam parados', async () => {
    const calls = await open();
    const dialog = document.createElement('div');
    dialog.setAttribute('role', 'dialog');
    document.body.appendChild(dialog);
    await userEvent.keyboard('2');
    await userEvent.keyboard('{Control>}{Enter}{/Control}');
    dialog.remove();
    expect(posts(calls)).toHaveLength(0);
    expect(window.location.search).toBe('?pergunta=Q-02');
  });
});
