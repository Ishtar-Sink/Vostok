import { cleanup, render, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Subtask } from '../../../shared/api';
import { SubtaskPage } from './subtask-page';

const subtask = (over: Partial<Subtask> = {}): Subtask => ({ id: 'SUB-01', title: 'Recusa o cupom vazio', kind: 'teste', status: 'pending', before_exit: null, after_exit: null, test_changed: false, reason: null, description: 'O cupom vazio passa a ser recusado.', stage: null, command: 'pnpm test cupom', steps: ['Escreva o teste do cupom vazio.'], delivery: null, started_at: null, done_at: null, ...over });
const DONE: Partial<Subtask> = { status: 'done', before_exit: 101, after_exit: 0, delivery: 'O cupom vazio é recusado com aviso.' };
const NO_DELIVERY = 'Sem entrega registrada.';
const LATER = 'A entrega é registrada na conclusão da subtarefa.';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });

interface Opening {
  spec?: string | null;
  id?: string;
  item?: Partial<Subtask>;
  detail?: object;
  status?: number;
}

function openPage({ spec = 'SPEC-001', id = 'SUB-01', item = {}, detail = {}, status = 200 }: Opening = {}) {
  const task = spec === null ? 'QT-001' : 'TASK-01';
  const body = {
    spec,
    state: { id: task, title: 'Validar o cupom', status: 'in_progress' },
    files: {},
    evidence: [],
    subtasks: { done: 0, total: 1, current: 'SUB-01', items: [subtask(item)] },
    ...detail,
  };
  const fetch = vi.fn((_url: string) => Promise.resolve(status === 200 ? json(body) : json({ erro: 'não encontrada' }, status)));
  vi.stubGlobal('fetch', fetch);
  render(<main><SubtaskPage spec={spec} task={task} subtask={id} version={0} /></main>);
  return fetch;
}

const ready = () => screen.findByRole('heading', { level: 1, name: 'Recusa o cupom vazio' });
const region = (name: string) => within(screen.getByRole('region', { name }));
const href = (name: string) => screen.getByRole('link', { name }).getAttribute('href');

async function violations() {
  const results = await axe.run(document.body, { rules: { 'color-contrast': { enabled: false } } });
  return results.violations.map((violation) => `${violation.id}: ${violation.nodes[0]?.html}`);
}

afterEach(() => { cleanup(); vi.unstubAllGlobals(); });

describe('página da subtarefa', () => {
  it('a concluída mostra descrição, passos, prova, resultados e entrega', async () => {
    openPage({ item: DONE });
    await ready();
    expect(screen.getByText('O cupom vazio passa a ser recusado.')).toBeTruthy();
    expect(region('Passos').getByRole('listitem').textContent).toContain('Escreva o teste do cupom vazio.');
    const proof = region('Prova e resultados');
    expect(proof.getByText('Teste')).toBeTruthy();
    expect(proof.getByText('pnpm test cupom')).toBeTruthy();
    expect(proof.getByText('Antes: falhou (101)')).toBeTruthy();
    expect(proof.getByText('Depois: passou (0)')).toBeTruthy();
    expect(region('Entrega').getByText('O cupom vazio é recusado com aviso.')).toBeTruthy();
    expect(href('TASK-01')).toBe('/tarefas/SPEC-001/TASK-01');
  });

  describe.each([
    [{ status: 'in_progress', stage: 'teste' }, 'Falta o teste'],
    [{ status: 'in_progress', stage: 'teste', kind: 'prova', reason: 'texto de ajuda' }, 'Falta rodar a prova'],
    [{ status: 'in_progress', stage: 'codigo', before_exit: 101 }, 'Falta o código'],
    [{ status: 'pending' }, null],
  ] as Array<[Partial<Subtask>, string | null]>)('%j', (item, text) => {
    it('diz se falta o teste, a prova ou o código', async () => {
      openPage({ item });
      await ready();
      expect(screen.queryAllByText(/^Falta /).map((node) => node.textContent)).toEqual(text ? [text] : []);
      if (item.reason) expect(screen.getByText('Sem teste: texto de ajuda')).toBeTruthy();
    });
  });

  it('a que está em execução ainda não tem entrega', async () => {
    openPage({ item: { status: 'in_progress', stage: 'codigo', before_exit: 101 } });
    await ready();
    expect(region('Entrega').getByText(LATER)).toBeTruthy();
  });

  describe.each(['done', 'cancelled'] as const)('%s', (status) => {
    it('a concluída e a cancelada sem frase dizem sem entrega registrada', async () => {
      openPage({ item: { status } });
      await ready();
      expect(region('Entrega').getByText(NO_DELIVERY)).toBeTruthy();
      expect(screen.queryByText(LATER)).toBeNull();
    });
  });

  it('a subtarefa sem descrição nem resultado diz o que falta', async () => {
    openPage({ item: { description: '', steps: [] } });
    await ready();
    expect(screen.getByText('Sem descrição.')).toBeTruthy();
    expect(region('Passos').getByText('Nenhum passo registrado.')).toBeTruthy();
    expect(region('Prova e resultados').getByText('Ainda sem resultado.')).toBeTruthy();
  });

  it('o passo com subitem e bloco de código aparece inteiro', async () => {
    openPage({ item: { steps: ['Um.\n- detalhe\n\n```sh\necho a\n```'] } });
    await ready();
    const steps = region('Passos');
    expect(steps.getByText('detalhe').closest('li')).toBeTruthy();
    expect(steps.getByText('echo a')).toBeTruthy();
    expect(steps.getByText('Um.')).toBeTruthy();
  });

  it('a subtarefa que não existe avisa e leva à tarefa', async () => {
    openPage({ id: 'SUB-09' });
    expect(await screen.findByText('Esta subtarefa não existe')).toBeTruthy();
    expect(screen.getByText('A TASK-01 não tem a SUB-09.')).toBeTruthy();
    expect(href('Abrir a TASK-01')).toBe('/tarefas/SPEC-001/TASK-01');
    cleanup();
    openPage({ detail: { subtasks: undefined } });
    expect(await screen.findByText('Esta subtarefa não existe')).toBeTruthy();
  });

  it('a avulsa liga a subtarefa à tarefa dela', async () => {
    const fetch = openPage({ spec: null });
    await ready();
    expect(fetch.mock.calls[0][0]).toBe('/api/tarefas/QT-001');
    expect(href('QT-001')).toBe('/tarefas/QT-001');
  });

  it('a tarefa arquivada abre a subtarefa só para leitura', async () => {
    openPage({ item: DONE, detail: { archived: true } });
    await ready();
    expect(screen.getByText('Arquivada')).toBeTruthy();
    expect(screen.queryAllByRole('textbox')).toEqual([]);
  });

  it('a tarefa que não abre mostra o erro', async () => {
    openPage({ status: 404 });
    expect(await screen.findByText('Não foi possível abrir SUB-01')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Tentar de novo' })).toBeTruthy();
  });

  it('a página da subtarefa não tem violações no axe', async () => {
    openPage({ item: DONE });
    await ready();
    expect(await violations()).toEqual([]);
  });
});
