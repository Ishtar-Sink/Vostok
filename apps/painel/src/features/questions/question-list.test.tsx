import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { answered, documentOf, mockFetch, question, QuestionsHarness, reply } from './questions-test-data';

beforeEach(() => {
  window.history.pushState(null, '', '/refinar/SPEC-001');
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const DOC = documentOf([
  answered('Q-01', 'A', { titulo: 'Recomendada aqui' }),
  answered('Q-02', 'B', { titulo: 'Outra aqui', vigente: reply('B', { comentario: 'Prefiro assim' }) }),
  question({ id: 'Q-03', titulo: 'Outro aqui', estado: 'respondida', vigente: reply('outro', { texto: 'Do meu jeito' }) }),
  question({ id: 'Q-04', titulo: 'Pendente aqui' }),
  question({ id: 'Q-05', titulo: 'Bloqueada aqui', estado: 'bloqueada', motivo: 'espera a Q-04', depende: { pergunta: 'Q-04' } }),
  question({ id: 'Q-06', titulo: 'Riscada aqui', estado: 'nao_se_aplica', motivo: 'a Q-01 dispensou' }),
  question({ id: 'Q-07', titulo: 'Rever aqui', estado: 'rever', vigente: reply('A') }),
]);

async function openList() {
  mockFetch({ 'GET /api/perguntas/SPEC-001': { status: 200, json: DOC } });
  render(<QuestionsHarness />);
  return within(await screen.findByRole('navigation', { name: 'Lista de perguntas' }));
}

const item = (list: ReturnType<typeof within>, id: string) => list.getByRole('button', { name: new RegExp(`^${id} ·`) });

describe('lista de perguntas', () => {
  it('a lista agrupa por spec e mostra o selo de cada estado', async () => {
    const list = await openList();
    expect(list.getByRole('group', { name: 'SPEC-001' })).toBeTruthy();
    const expected: Record<string, string> = {
      'Q-01': 'Recomendada',
      'Q-02': 'Outra opção',
      'Q-03': 'Outro',
      'Q-04': 'Pendente',
      'Q-05': 'Bloqueada',
      'Q-06': 'Não se aplica',
      'Q-07': 'Rever',
    };
    for (const [id, label] of Object.entries(expected)) expect(item(list, id).textContent).toContain(label);
    expect(list.getByText('3 de 6 respondidas')).toBeTruthy();
  });

  it('o filtro Pendentes mostra pendente, bloqueada e rever', async () => {
    const list = await openList();
    await userEvent.click(list.getByRole('radio', { name: 'Pendentes' }));
    expect(list.getAllByRole('button').filter((button) => /^Q-\d\d ·/.test(button.textContent ?? '')).map((button) => button.textContent?.slice(0, 4))).toEqual(['Q-04', 'Q-05', 'Q-07']);
  });

  it('o filtro Respondidas mostra recomendada, outra opção e outro', async () => {
    const list = await openList();
    await userEvent.click(list.getByRole('radio', { name: 'Respondidas' }));
    expect(list.getAllByRole('button').filter((button) => /^Q-\d\d ·/.test(button.textContent ?? '')).map((button) => button.textContent?.slice(0, 4))).toEqual(['Q-01', 'Q-02', 'Q-03']);
  });

  it('o filtro Com comentário mostra só a resposta com comentário', async () => {
    const list = await openList();
    await userEvent.click(list.getByRole('radio', { name: 'Com comentário' }));
    expect(list.getAllByRole('button').filter((button) => /^Q-\d\d ·/.test(button.textContent ?? '')).map((button) => button.textContent?.slice(0, 4))).toEqual(['Q-02']);
  });

  it('o filtro Todas volta a mostrar tudo', async () => {
    const list = await openList();
    await userEvent.click(list.getByRole('radio', { name: 'Pendentes' }));
    await userEvent.click(list.getByRole('radio', { name: 'Todas' }));
    expect(list.getAllByRole('button').filter((button) => /^Q-\d\d ·/.test(button.textContent ?? ''))).toHaveLength(7);
  });

  it('a pergunta não se aplica aparece riscada na lista', async () => {
    const list = await openList();
    expect(item(list, 'Q-06').getAttribute('data-state')).toBe('skipped');
  });

  it('a bloqueada aparece com o cadeado na lista', async () => {
    const list = await openList();
    expect(item(list, 'Q-05').getAttribute('data-state')).toBe('blocked');
  });

  it('clicar numa pergunta da lista abre o endereço dela', async () => {
    const list = await openList();
    await userEvent.click(item(list, 'Q-02'));
    expect(window.location.search).toBe('?pergunta=Q-02');
  });
});
