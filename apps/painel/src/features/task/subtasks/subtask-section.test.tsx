import { cleanup, render, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Subtask, SubtaskList } from '../../../shared/api';
import { TaskPage } from '../task-page';
import { SubtaskSection } from './subtask-section';

const subtask = (id: string, title: string, over: Partial<Subtask> = {}): Subtask => ({ id, title, kind: 'teste', status: 'pending', before_exit: null, after_exit: null, test_changed: false, reason: null, description: '', stage: null, command: '', steps: [], delivery: null, started_at: null, done_at: null, ...over });
const DONE: Partial<Subtask> = { status: 'done', before_exit: 101, after_exit: 0 };
const LIST: SubtaskList = {
  done: 3,
  total: 5,
  current: 'SUB-04',
  items: [
    subtask('SUB-01', 'Recusa o cupom vazio', DONE),
    subtask('SUB-02', 'Recusa o cupom vencido', { ...DONE, test_changed: true }),
    subtask('SUB-03', 'Texto de ajuda do cupom', { ...DONE, kind: 'prova', before_exit: 0, reason: 'texto de ajuda' }),
    subtask('SUB-04', 'Aplica o desconto no total', { status: 'in_progress', stage: 'codigo', before_exit: 101 }),
    subtask('SUB-05', 'Mostra o desconto no recibo'),
  ],
};
const IDS = LIST.items.map((item) => item.id);
const CHANGED = 'o teste mudou depois da falha';
const ALREADY_PASSED = 'já passava antes';
const TODAY = ['Resumo executivo', 'Detalhes técnicos', 'Critérios de conclusão'];
const WITH_SUBTASKS = ['Resumo executivo', 'Subtarefas', 'Detalhes técnicos', 'Critérios de conclusão'];

const section = () => screen.getByRole('region', { name: 'Subtarefas' });
const items = () => within(section()).getAllByRole('listitem');
const itemOf = (id: string) => within(section()).getByText(id).closest('li') as HTMLElement;
/** IDs das subtarefas em que o texto aparece. */
const idsWith = (text: string | RegExp) => IDS.filter((id) => within(itemOf(id)).queryAllByText(text).length > 0);

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
const SPEC_DETAIL = { meta: { id: 'SPEC-001', title: 'Cupons', status: 'planned' }, path: 'p', plan: true, markdown: '# S\n', tasks: [] };

async function openPage(spec: string | null, over: object = {}, state: object = {}) {
  const id = spec === null ? 'QT-001' : 'TASK-01';
  const detail = {
    spec,
    state: { id, title: 'Validar o cupom', description: 'Descrição', status: 'in_progress', profile: 'padrao', persona: 'dev', depends_on: '', attempts: '0', tests_result: '', regression_result: '', evidence_result: '', ...state },
    files: { executivo: '## Resumo\nTexto executivo.', tecnico: '## T\nTexto técnico.', criterios: '## C\n- [ ] item' },
    evidence: [],
    ...over,
  };
  const reply = (url: string) => {
    if (url === '/api/specs/SPEC-001') return json(SPEC_DETAIL);
    return url.startsWith('/api/tarefas/') ? json(detail) : json({ erro: 'não encontrada' }, 404);
  };
  vi.stubGlobal('fetch', vi.fn((url: string) => Promise.resolve(reply(url))));
  history.replaceState(null, '', spec === null ? `/tarefas/${id}` : `/tarefas/${spec}/${id}`);
  render(<TaskPage spec={spec} task={id} version={0} />);
  await screen.findByText('Texto executivo.');
}

const sectionTitles = () => screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);

async function violations() {
  const results = await axe.run(document.body, { rules: { 'color-contrast': { enabled: false } } });
  return results.violations.map((violation) => `${violation.id}: ${violation.nodes[0]?.html}`);
}

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
});
beforeEach(() => { history.replaceState(null, '', '/'); });
afterEach(() => { cleanup(); vi.unstubAllGlobals(); history.replaceState(null, '', '/'); });

describe('seção Subtarefas', () => {
  it('mostra cada subtarefa com título e estado em texto', () => {
    render(<SubtaskSection subtasks={LIST} />);
    expect(within(section()).getByRole('heading', { level: 2, name: 'Subtarefas' })).toBeTruthy();
    expect(within(section()).getByText('3 de 5')).toBeTruthy();
    const expected = [
      ['SUB-01', 'Recusa o cupom vazio', 'concluída'],
      ['SUB-02', 'Recusa o cupom vencido', 'concluída'],
      ['SUB-03', 'Texto de ajuda do cupom', 'concluída'],
      ['SUB-04', 'Aplica o desconto no total', 'em execução'],
      ['SUB-05', 'Mostra o desconto no recibo', 'pendente'],
    ];
    expect(items()).toHaveLength(expected.length);
    items().forEach((item, index) => {
      for (const text of expected[index]) expect(within(item).getByText(text)).toBeTruthy();
    });
  });

  it('mostra bloqueada e cancelada com os nomes da tarefa', () => {
    const list = [
      subtask('SUB-01', 'Aplica o desconto', { status: 'blocked', stage: 'teste' }),
      subtask('SUB-02', 'Mostra o desconto', { status: 'cancelled' }),
    ];
    render(<SubtaskSection subtasks={{ done: 0, total: 2, current: 'SUB-01', items: list }} />);
    expect(within(itemOf('SUB-01')).getByText('bloqueada')).toBeTruthy();
    expect(within(itemOf('SUB-02')).getByText('cancelada')).toBeTruthy();
  });

  it('mostra só os resultados que existem', () => {
    render(<SubtaskSection subtasks={LIST} />);
    expect(within(itemOf('SUB-01')).getByText('Antes: falhou (101)')).toBeTruthy();
    expect(within(itemOf('SUB-01')).getByText('Depois: passou (0)')).toBeTruthy();
    expect(within(itemOf('SUB-04')).getByText('Antes: falhou (101)')).toBeTruthy();
    expect(idsWith(/^Antes:/)).toEqual(['SUB-01', 'SUB-02', 'SUB-03', 'SUB-04']);
    expect(idsWith(/^Depois:/)).toEqual(['SUB-01', 'SUB-02', 'SUB-03']);
  });

  it('avisa que o teste mudou ou que a prova já passava', () => {
    render(<SubtaskSection subtasks={LIST} />);
    expect(idsWith(CHANGED)).toEqual(['SUB-02']);
    expect(idsWith(ALREADY_PASSED)).toEqual(['SUB-03']);
    cleanup();
    const both = LIST.items.map((item) => (item.id === 'SUB-03' ? { ...item, test_changed: true } : item));
    render(<SubtaskSection subtasks={{ ...LIST, items: both }} />);
    expect(idsWith(CHANGED)).toEqual(['SUB-02', 'SUB-03']);
    expect(idsWith(ALREADY_PASSED)).toEqual([]);
  });

  it('mostra o motivo da prova sem teste', () => {
    render(<SubtaskSection subtasks={LIST} />);
    expect(within(itemOf('SUB-03')).getByText('Sem teste: texto de ajuda')).toBeTruthy();
    expect(idsWith(/^Sem teste:/)).toEqual(['SUB-03']);
  });

  it('marca só a próxima subtarefa', () => {
    const marked = () => items().filter((item) => item.getAttribute('aria-current') === 'step');
    render(<SubtaskSection subtasks={LIST} />);
    expect(marked()).toEqual([itemOf('SUB-04')]);
    expect(idsWith('próxima')).toEqual(['SUB-04']);
    cleanup();
    render(<SubtaskSection subtasks={{ ...LIST, current: null }} />);
    expect(marked()).toEqual([]);
    expect(idsWith('próxima')).toEqual([]);
  });

  it('a seção não tem violações no axe', async () => {
    render(<main><h1>Validar o cupom</h1><SubtaskSection subtasks={LIST} /></main>);
    expect(items()).toHaveLength(LIST.total);
    expect(await violations()).toEqual([]);
  });
});

describe('subtarefas na página da tarefa', () => {
  it('a página mostra a seção depois do resumo executivo', async () => {
    await openPage('SPEC-001', { subtasks: LIST });
    expect(sectionTitles()).toEqual(WITH_SUBTASKS);
    expect(items()).toHaveLength(LIST.total);
  });

  it('a tarefa avulsa também mostra a seção', async () => {
    await openPage(null, { subtasks: LIST });
    expect(sectionTitles()).toEqual(WITH_SUBTASKS);
    expect(within(section()).getByText('3 de 5')).toBeTruthy();
  });

  it('a tarefa sem subtarefas mantém as seções de hoje', async () => {
    await openPage('SPEC-001', {}, { subtasks: '' });
    expect(sectionTitles()).toEqual(TODAY);
  });
});
