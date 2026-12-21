import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { documentOf, mockFetch, question, QuestionsHarness, reply } from './questions-test-data';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const BLOCKED = question({ id: 'Q-02', titulo: 'Dependente', estado: 'bloqueada', motivo: 'espera a Q-01', depende: { pergunta: 'Q-01', opcao: 'B' } });
const SKIPPED = question({ id: 'Q-03', titulo: 'Dispensada', estado: 'nao_se_aplica', motivo: 'a Q-01 escolheu A', vigente: reply('A') });
const REVER = question({ id: 'Q-04', titulo: 'Revista', estado: 'rever', motivo: 'a Q-01 mudou', vigente: reply('B') });
const DOC = documentOf([question({ id: 'Q-01', titulo: 'Origem' }), BLOCKED, SKIPPED, REVER]);

async function open(id: string, doc = DOC) {
  window.history.pushState(null, '', `/refinar/SPEC-001?pergunta=${encodeURIComponent(id)}`);
  mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 200, json: doc } });
  render(<QuestionsHarness />);
  return screen.findByRole('heading', { level: 1 });
}


describe('dependência', () => {
  it('a bloqueada mostra o cadeado e o elo Responder a Q-01 primeiro', async () => {
    await open('Q-02');
    const notice = screen.getByRole('complementary', { name: 'Bloqueada: espera a Q-01' });
    expect(notice.querySelector('svg')).toBeTruthy();
    expect(within(notice).getByRole('link', { name: 'Responder a Q-01 primeiro' }).getAttribute('href')).toBe('/refinar/SPEC-001?pergunta=Q-01');
  });

  it('o elo leva à pergunta de origem', async () => {
    await open('Q-02');
    await userEvent.click(screen.getByRole('link', { name: 'Responder a Q-01 primeiro' }));
    expect(window.location.search).toBe('?pergunta=Q-01');
    expect(await screen.findByRole('heading', { level: 1, name: 'Origem' })).toBeTruthy();
  });

  it('a bloqueada desliga as opções e o botão Recomendada', async () => {
    await open('Q-02');
    for (const name of [/^A · Arquivo/, /^B · Navegador/]) expect((screen.getByRole('button', { name }) as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByRole('button', { name: 'Aceitar a recomendação (R)' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('a não se aplica aparece riscada com o motivo', async () => {
    const title = await open('Q-03');
    expect(title.className).toMatch(/struck/);
    expect(screen.getByText(/a Q-01 escolheu A\. Ela sai da contagem e fica visível, riscada\. A resposta antiga continua guardada\./)).toBeTruthy();
  });

  it('a não se aplica desliga as opções', async () => {
    await open('Q-03');
    expect((screen.getByRole('button', { name: /^A · Arquivo/ }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('a em rever mostra a resposta antiga mantida', async () => {
    await open('Q-04');
    expect(screen.getByText('A resposta antiga (Navegador) foi mantida. Escolha uma opção para confirmar ou trocar.')).toBeTruthy();
    expect(screen.getByRole('complementary', { name: 'Rever: a Q-01 mudou' })).toBeTruthy();
    expect((screen.getByRole('button', { name: /^A · Arquivo/ }) as HTMLButtonElement).disabled).toBe(false);
  });

  it('a dependência de herdada leva ao ID do projeto', async () => {
    const origin = question({ id: 'PRJ-001/Q-01', escopo: 'PRJ-001', titulo: 'Origem do projeto' });
    const dependent = question({ id: 'PRJ-001/Q-02', escopo: 'PRJ-001', titulo: 'Dependente do projeto', estado: 'bloqueada', motivo: 'espera', depende: { pergunta: 'Q-01' } });
    await open('PRJ-001/Q-02', documentOf([question()], [origin, dependent]));
    expect(screen.getByRole('link', { name: 'Responder a Q-01 primeiro' }).getAttribute('href')).toBe('/refinar/SPEC-001?pergunta=PRJ-001%2FQ-01');
  });

  it('a origem que não vale para a spec manda responder no escopo do projeto', async () => {
    const dependent = question({ id: 'PRJ-001/Q-02', escopo: 'PRJ-001', titulo: 'Sem origem', estado: 'bloqueada', motivo: 'espera', depende: { pergunta: 'Q-09' } });
    await open('PRJ-001/Q-02', documentOf([question()], [dependent]));
    expect(screen.queryByRole('link', { name: /Responder a/ })).toBeNull();
    expect(screen.getByText('Responda a Q-09 no escopo do projeto.')).toBeTruthy();
  });
});
