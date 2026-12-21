import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { answered, documentOf, mockFetch, question, QuestionsHarness } from './questions-test-data';
import type { QuestionsDocument } from './questions-types';

beforeEach(() => {
  window.history.pushState(null, '', '/refinar/SPEC-001');
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const RICH = question({ id: 'Q-01', hoje: 'Hoje é assim.', spec_preve: 'A spec prevê isto.', sugerido_em: 'estudo', codigo: { antes: 'a: 1', depois: 'a: 2' }, exemplo: 'Um exemplo.' });
const DOC = documentOf([RICH, question({ id: 'Q-02', titulo: 'Segunda' }), question({ id: 'Q-03', titulo: 'Bloqueada', estado: 'bloqueada', motivo: 'espera', depende: { pergunta: 'Q-01' } })]);

async function open(view: string | null, doc: QuestionsDocument = DOC, post = 'POST /api/perguntas/SPEC-001/Q-01/responder') {
  window.history.pushState(null, '', view ? `/refinar/SPEC-001?pergunta=${view}` : '/refinar/SPEC-001');
  mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 200, json: doc }, [post]: { status: 500, text: 'disco' } });
  render(<QuestionsHarness />);
  if (doc.perguntas.length === 0) return screen.findByText('Nenhuma pergunta aberta');
  return screen.findByRole('heading', { level: 1 });
}

async function violations() {
  const results = await axe.run(document.body, { rules: { 'color-contrast': { enabled: false } } });
  return results.violations.map((violation) => `${violation.id}: ${violation.nodes[0]?.html}`);
}

describe('acessibilidade da tela de perguntas', () => {
  it('a abertura não tem violações no axe', async () => {
    await open(null);
    expect(await violations()).toEqual([]);
  });

  it('a pergunta não tem violações no axe', async () => {
    await open('Q-01');
    expect(await violations()).toEqual([]);
  });

  it('a pergunta bloqueada não tem violações no axe', async () => {
    await open('Q-03');
    expect(await violations()).toEqual([]);
  });

  it('o estado vazio não tem violações no axe', async () => {
    await open(null, documentOf([]));
    expect(await violations()).toEqual([]);
  });

  it('o foco vai ao título ao trocar de pergunta', async () => {
    const title = await open('Q-01');
    await waitFor(() => expect(document.activeElement).toBe(title));
    await userEvent.keyboard('{Control>}{Enter}{/Control}');
    const next = await screen.findByRole('heading', { level: 1, name: 'Segunda' });
    await waitFor(() => expect(document.activeElement).toBe(next));
  });

  it('as opções são botões com aria-pressed que descrevem a consequência', async () => {
    await open('Q-01');
    mockFetch({});
    const button = screen.getByRole('button', { name: /^A · Arquivo/ });
    expect(button.getAttribute('aria-pressed')).toBe('false');
    const description = document.getElementById(button.getAttribute('aria-describedby') ?? '');
    expect(description?.textContent).toBe('Painel e chat usam o mesmo arquivo.');
  });

  it('o cartão da opção traz o selo de recomendada e a consequência dentro do botão', async () => {
    await open('Q-01', documentOf([question({ id: 'Q-01' })]));
    const recommended = screen.getByRole('button', { name: 'A · Arquivo Recomendada' });
    expect(recommended.textContent).toContain('Painel e chat usam o mesmo arquivo.');
    expect(screen.getByRole('button', { name: 'B · Navegador' })).toBeTruthy();
  });

  it('a opção escolhida não ganha selo', async () => {
    await open('Q-01', documentOf([answered('Q-01', 'B')]));
    expect(screen.getByRole('button', { name: 'B · Navegador' }).getAttribute('aria-pressed')).toBe('true');
    expect(screen.queryByText('Sua resposta')).toBeNull();
  });

  it('o aviso de gravação é uma região de status', async () => {
    await open('Q-01', documentOf([answered('Q-01', 'A')]));
    expect(screen.getByRole('status').textContent).toBe('Salvo às 19:30 · painel');
  });

  it('o aviso de erro é um alerta', async () => {
    await open('Q-01', documentOf([question({ id: 'Q-01' })]));
    await userEvent.click(screen.getByRole('button', { name: /^B · Navegador/ }));
    expect((await screen.findByRole('alert')).textContent).toContain('O painel não conseguiu gravar: tente de novo.');
  });
});
