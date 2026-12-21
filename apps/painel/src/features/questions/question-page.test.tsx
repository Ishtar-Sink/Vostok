import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { QuestionsPage } from './question-page';
import { emptyText, inheritedText, openingTitle, placesText } from './questions-text';
import { answered, documentOf, mockFetch, question, QuestionsHarness, reply } from './questions-test-data';

beforeAll(() => {
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});

beforeEach(() => {
  window.history.pushState(null, '', '/refinar/SPEC-001');
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const RICH = question({
  id: 'Q-01',
  hoje: 'As respostas só existem no chat.',
  spec_preve: 'O estudo recomenda um arquivo por escopo.',
  sugerido_em: 'docs/estudos/redesign-do-painel.md, decisão 8',
  codigo: { antes: 'a: 1', depois: 'a: 2', linguagem: 'yaml' },
});
const THREE = documentOf([RICH, question({ id: 'Q-02', titulo: 'Qual o nome?' }), answered('Q-03', 'A', { titulo: 'Quantas rodadas?' })]);

function serve(doc = THREE, scope = 'SPEC-001') {
  return mockFetch({ [`GET /api/perguntas/${scope}`]: { status: 200, json: doc } });
}

const headingOf = (name: string | RegExp) => screen.findByRole('heading', { level: 1, name });

describe('abertura', () => {
  it('a abertura diz quantas perguntas há, de quais specs e onde as respostas ficam', async () => {
    serve();
    render(<QuestionsHarness />);
    await headingOf(openingTitle(3, 1));
    expect(screen.getByText(placesText(THREE.arquivo, THREE.decisoes))).toBeTruthy();
    expect(within(screen.getByRole('list', { name: 'Specs' })).getByText('SPEC-001')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Continuar da Q-01' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Ir para a revisão' })).toBeTruthy();
  });

  it('a abertura de escopo de projeto junta as specs das perguntas', async () => {
    const doc = documentOf([question({ specs: ['SPEC-001', 'SPEC-002'] }), question({ id: 'Q-02', specs: ['SPEC-002'] })], [], { escopo: 'PRJ-001' });
    serve(doc, 'PRJ-001');
    window.history.pushState(null, '', '/refinar/PRJ-001');
    render(<QuestionsHarness scope="PRJ-001" />);
    await headingOf('2 perguntas de 2 specs');
    const specs = within(screen.getByRole('list', { name: 'Specs' }));
    expect(specs.getAllByRole('listitem').map((entry) => entry.textContent)).toEqual(['SPEC-001', 'SPEC-002']);
  });

  it('a abertura só com herdadas conta as herdadas e a spec aberta', async () => {
    const inherited = question({ id: 'PRJ-001/Q-01', escopo: 'PRJ-001', specs: ['SPEC-001', 'SPEC-002'] });
    serve(documentOf([], [inherited], { total: 0 }));
    render(<QuestionsHarness />);
    await headingOf('1 pergunta de 1 spec');
  });

  it('a abertura se atualiza quando o chat responde', async () => {
    window.history.pushState(null, '', '/refinar/SPEC-001?pergunta=Q-01');
    let current = documentOf([question()]);
    mockFetch({ 'GET /api/perguntas/SPEC-001': () => ({ status: 200, json: current }) });
    const { rerender } = render(<QuestionsPage scope="SPEC-001" view="Q-01" version={0} />);
    expect(await screen.findByText('Ainda sem resposta')).toBeTruthy();
    current = documentOf([answered('Q-01', 'B', { vigente: reply('B', { origem: 'chat' }) })]);
    rerender(<QuestionsPage scope="SPEC-001" view="Q-01" version={1} />);
    expect(await screen.findByText('Salvo às 19:30 · chat')).toBeTruthy();
  });
});

describe('pergunta', () => {
  it('cada pergunta mostra os blocos na ordem de leitura', async () => {
    window.history.pushState(null, '', '/refinar/SPEC-001?pergunta=Q-01');
    serve();
    render(<QuestionsHarness />);
    const title = await headingOf('Onde gravar?');
    const decide = screen.getByRole('heading', { name: 'O que se decide' });
    const today = screen.getByRole('heading', { name: 'Hoje' });
    const planned = screen.getByRole('heading', { name: 'O que a spec prevê' });
    const consequence = screen.getByText('Painel e chat usam o mesmo arquivo.');
    const recommendation = screen.getByText('Recomendação: A · Arquivo');
    const suggested = screen.getByRole('heading', { name: 'Já sugerido em…' });
    const before = screen.getByRole('region', { name: 'Antes' });
    const after = screen.getByRole('region', { name: 'Depois' });
    const sequence = [title, decide, today, planned, consequence, recommendation, suggested, before, after];
    for (let index = 1; index < sequence.length; index += 1) {
      expect(sequence[index - 1].compareDocumentPosition(sequence[index]) & Node.DOCUMENT_POSITION_FOLLOWING, `bloco ${index}`).toBeTruthy();
    }
    expect(today.closest('section')?.parentElement).toBe(planned.closest('section')?.parentElement);
    expect(screen.getByText('Paridade com o chat.')).toBeTruthy();
    expect(screen.getByText('docs/estudos/redesign-do-painel.md, decisão 8')).toBeTruthy();
  });

  it('pergunta que não existe mostra Pergunta não encontrada', async () => {
    window.history.pushState(null, '', '/refinar/SPEC-001?pergunta=Q-99');
    serve();
    render(<QuestionsHarness />);
    expect(await screen.findByText('Pergunta não encontrada')).toBeTruthy();
  });

  it('a pergunta herdada mostra o projeto de origem', async () => {
    window.history.pushState(null, '', '/refinar/SPEC-001?pergunta=PRJ-001%2FQ-01');
    const inherited = question({ id: 'PRJ-001/Q-01', escopo: 'PRJ-001', titulo: 'Quem fecha?' });
    serve(documentOf([question()], [inherited]));
    render(<QuestionsHarness />);
    await headingOf('Quem fecha?');
    expect(screen.getByText(inheritedText('PRJ-001'))).toBeTruthy();
  });
});

describe('estados da leitura', () => {
  it('escopo sem perguntas mostra o estado vazio com a frase para o chat', async () => {
    serve(documentOf([]));
    render(<QuestionsHarness />);
    expect(await screen.findByText(emptyText('SPEC-001'))).toBeTruthy();
    expect(screen.getByText('Nenhuma pergunta aberta')).toBeTruthy();
  });

  it('escopo sem o arquivo (sha256 vazio) mostra o estado vazio', async () => {
    serve(documentOf([], [], { sha256: '' }));
    render(<QuestionsHarness />);
    expect(await screen.findByText(emptyText('SPEC-001'))).toBeTruthy();
  });

  it('escopo inexistente mostra não encontrado', async () => {
    mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 404, text: 'sem' } });
    render(<QuestionsHarness />);
    expect(await screen.findByText('Escopo não encontrado')).toBeTruthy();
    expect(screen.getByText('Não há SPEC-001 nesta pasta.')).toBeTruthy();
  });

  it('erro de leitura mostra a falha com tentar de novo', async () => {
    mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 500, text: 'disco' } });
    render(<QuestionsHarness />);
    const alert = await screen.findByRole('alert');
    expect(within(alert).getByText('Erro 500.')).toBeTruthy();
    expect(within(alert).getByRole('button', { name: 'Tentar de novo' })).toBeTruthy();
  });
});

describe('Esc', () => {
  it('Esc fecha a tela e leva ao Início', async () => {
    serve();
    render(<QuestionsHarness />);
    await headingOf(openingTitle(3, 1));
    await userEvent.keyboard('{Escape}');
    expect(window.location.pathname).toBe('/');
  });

  it('Esc no campo de texto só sai do campo', async () => {
    window.history.pushState(null, '', '/refinar/SPEC-001?pergunta=Q-01');
    serve();
    render(<QuestionsHarness />);
    await headingOf('Onde gravar?');
    const field = screen.getByRole('textbox', { name: 'Comentário (opcional)' });
    await userEvent.click(field);
    await userEvent.keyboard('{Escape}');
    expect(window.location.pathname).toBe('/refinar/SPEC-001');
    expect(document.activeElement).not.toBe(field);
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(window.location.pathname).toBe('/'));
  });
});
