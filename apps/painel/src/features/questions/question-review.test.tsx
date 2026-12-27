import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CONCLUDE_OFF, CONCLUDED_TITLE, concludedPhrase } from './questions-text';
import { answered, documentOf, mockFetch, question, QuestionsHarness, reply, type MockCall } from './questions-test-data';
import type { QuestionsDocument } from './questions-types';

beforeEach(() => {
  window.history.pushState(null, '', '/refinar/SPEC-001?pergunta=revisao');
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

async function open(doc: QuestionsDocument): Promise<MockCall[]> {
  const calls = mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 200, json: doc } });
  render(<QuestionsHarness />);
  await screen.findByRole('heading', { level: 1 });
  return calls;
}

const conclude = () => screen.getByRole('button', { name: 'Concluir o refinamento' }) as HTMLButtonElement;

describe('revisão final', () => {
  it('a revisão lista todas as respostas e a contagem por estado', async () => {
    await open(
      documentOf([
        answered('Q-01', 'A', { titulo: 'Primeira' }),
        answered('Q-02', 'B', { titulo: 'Segunda', vigente: reply('B', { comentario: 'Porque sim' }) }),
        question({ id: 'Q-03', titulo: 'Terceira', estado: 'nao_se_aplica', motivo: 'dispensada' }),
      ]),
    );
    expect(screen.getByRole('heading', { level: 1, name: 'Todas as perguntas têm resposta' })).toBeTruthy();
    const table = screen.getByRole('table', { name: 'Respostas do refinamento' });
    expect(within(table).getAllByRole('row')).toHaveLength(4);
    expect(within(table).getByText('A · Arquivo')).toBeTruthy();
    expect(within(table).getByText('B · Navegador')).toBeTruthy();
    expect(within(table).getByText('Porque sim')).toBeTruthy();
    expect(screen.getByText('Não se aplica', { selector: 'dt' })).toBeTruthy();
  });

  it('com pergunta em rever mostra a pendência e não deixa concluir', async () => {
    await open(documentOf([answered('Q-01', 'A'), question({ id: 'Q-02', titulo: 'Revista', estado: 'rever', vigente: reply('A'), motivo: 'mudou' })]));
    expect(screen.getByRole('heading', { level: 1, name: 'Faltam 1 para decidir' })).toBeTruthy();
    expect(conclude().disabled).toBe(true);
    expect(screen.getByText(CONCLUDE_OFF)).toBeTruthy();
    const pendencies = screen.getByRole('complementary', { name: 'Pendências' });
    expect(within(pendencies).getByRole('link', { name: 'Q-02 · Revista (Rever)' }).getAttribute('href')).toBe('/refinar/SPEC-001?pergunta=Q-02');
  });

  it('com pergunta pendente não deixa concluir', async () => {
    await open(documentOf([answered('Q-01', 'A'), question({ id: 'Q-02' })]));
    expect(conclude().disabled).toBe(true);
  });

  it('com herdada pendente não deixa concluir, mesmo com pendentes da API em 0', async () => {
    const inherited = question({ id: 'PRJ-001/Q-01', escopo: 'PRJ-001', titulo: 'Do projeto' });
    await open(documentOf([answered('Q-01', 'A')], [inherited], { pendentes: 0 }));
    expect(conclude().disabled).toBe(true);
    expect(screen.getByRole('heading', { level: 1, name: 'Faltam 1 para decidir' })).toBeTruthy();
    expect(screen.getByRole('link', { name: 'PRJ-001/Q-01 · Do projeto (Pendente)' }).getAttribute('href')).toBe('/refinar/SPEC-001?pergunta=PRJ-001%2FQ-01');
  });

  it('a bloqueada aparece na lista e não trava a conclusão sozinha', async () => {
    await open(documentOf([answered('Q-01', 'A'), question({ id: 'Q-02', titulo: 'Esperando', estado: 'bloqueada', motivo: 'espera', depende: { pergunta: 'Q-01' } })]));
    expect(screen.getByRole('cell', { name: 'Esperando' })).toBeTruthy();
    expect(conclude().disabled).toBe(false);
  });

  it('tudo respondido libera Concluir e copia a frase para o chat', async () => {
    const writeText = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    const calls = await open(documentOf([answered('Q-01', 'A')]));
    await userEvent.click(conclude());
    expect(screen.getByText(CONCLUDED_TITLE)).toBeTruthy();
    expect(screen.getByText(concludedPhrase('SPEC-001'))).toBeTruthy();
    await userEvent.click(screen.getByRole('button', { name: 'Copiar a frase “continue o refinamento da SPEC-001”' }));
    expect(writeText).toHaveBeenCalledWith('continue o refinamento da SPEC-001');
    expect(calls.filter((call) => call.method === 'POST')).toHaveLength(0);
    await userEvent.click(screen.getByRole('button', { name: 'Voltar ao Início' }));
    expect(window.location.pathname).toBe('/');
  });

  it('a revisão não tem violações no axe', async () => {
    await open(documentOf([answered('Q-01', 'A'), question({ id: 'Q-02', estado: 'rever', vigente: reply('A'), motivo: 'mudou' })]));
    const results = await axe.run(document.body, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations.map((violation) => `${violation.id}: ${violation.nodes[0]?.html}`)).toEqual([]);
  });
});
