import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { HomePage } from './features/home/home-page';
import { SpecPage } from './features/spec/spec-page';
import { SpecTasks } from './features/spec/spec-tasks';
import { meta, task } from './features/work/work-fixture';
import { WorkPage } from './features/work/work-page';
import { ActiveList } from './layout/active-list';
import type { OpenSpec } from './shared/api';
import { DEFAULT_WORK_PARAMS } from './shared/work-address';

const reviewing = (id: string, a_conferir: number) => task(id, 'awaiting_review', { evidence_counts: { a_conferir, nao_geradas: 0, recusadas: 0, conferidas: 1 }, pending_reviews: a_conferir });
const spec = (tasks: OpenSpec['tasks']): OpenSpec => ({ meta: meta('SPEC-001', { status: 'planned' }), plan: true, plan_outdated: false, tasks });

interface Case {
  /** Pendência da spec, com as palavras da barra lateral, da Árvore, da Lista e da página dela. */
  text: string;
  open: OpenSpec;
  /** O verbo e a quantidade da linha do Início (RF-38 e RF-40). */
  home: string[];
  /** A ação de cada tarefa na aba Tarefas e no Quadro, pela tabela "Ação da tarefa" (RF-33). */
  actions: string[];
  /** O Quadro só mostra o texto da ação que espera o usuário. */
  card: string[];
}

const CASES: Case[] = [
  { text: '1 bloqueada', open: spec([task('TASK-01', 'blocked'), reviewing('TASK-02', 2)]), home: ['Destravar'], actions: ['Destravar', 'Conferir 2 evidências'], card: ['Destravar', 'Conferir 2 evidências'] },
  { text: '3 a conferir', open: spec([reviewing('TASK-01', 3)]), home: ['Conferir', '3 evidências'], actions: ['Conferir 3 evidências'], card: ['Conferir 3 evidências'] },
  { text: '2 aprovações', open: spec([task('TASK-01', 'pending'), task('TASK-02', 'pending')]), home: ['Aprovar tarefas', '2 tarefas'], actions: ['Aprovar tarefa', 'Aprovar tarefa'], card: ['Aprovar tarefa', 'Aprovar tarefa'] },
  { text: '2 em execução', open: spec([task('TASK-01', 'in_progress'), task('TASK-02', 'in_progress')]), home: ['Em execução', '2 tarefas'], actions: ['—', '—'], card: [] },
  { text: 'aguarda o agente', open: spec([reviewing('TASK-01', 0)]), home: ['Aguarda o agente', '1 tarefa'], actions: ['aguarda o agente'], card: [] },
];

const NAMED = CASES.map((item) => [item.text, item] as const);

function serve(open: OpenSpec) {
  const answers: [string, object][] = [
    ['/api/visao', { project: 'Loja', specs: [open], archived: [] }],
    ['/api/projetos', { projects: [] }],
    ['/api/specs/SPEC-001', { ...open, path: 'vostok/work/specs/SPEC-001.md', markdown: '# Título\n\n## Objetivo\n\nTexto.\n' }],
  ];
  vi.stubGlobal('fetch', vi.fn((url: string) => {
    const body = answers.find(([path]) => url.startsWith(path))?.[1];
    return Promise.resolve(body ? Response.json(body) : new Response('', { status: 404 }));
  }));
}

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  window.history.replaceState(null, '', '/');
});

const countOf = (texts: string[], text: string) => texts.filter((item) => item === text).length;

describe('palavras da pendência', () => {
  it.each(NAMED)('"%s" é o mesmo texto na barra lateral, na Árvore, na Lista e na página da spec', async (_name, { text, open }) => {
    serve(open);
    render(<ActiveList specs={[open]} />);
    expect(within(screen.getByRole('navigation', { name: 'Em andamento' })).getByText(text)).toBeTruthy();
    for (const [view, role] of [['arvore', 'treegrid'], ['lista', 'table']] as const) {
      cleanup();
      render(<WorkPage params={{ ...DEFAULT_WORK_PARAMS, view }} version={0} />);
      expect(within(await screen.findByRole(role)).getAllByText(text).length).toBeGreaterThan(0);
    }
    cleanup();
    render(<SpecPage id="SPEC-001" view="documento" version={0} />);
    expect(within(await screen.findByRole('region', { name: 'O essencial' })).getByText(text)).toBeTruthy();
  });

  it.each(NAMED)('"%s" aparece no Início com o verbo e a mesma quantidade', async (_name, { open, home }) => {
    serve(open);
    render(<HomePage version={0} />);
    await screen.findByRole('heading', { level: 1, name: 'Início' });
    const row = screen.getAllByRole('link')[0];
    for (const word of home) expect(row.textContent).toContain(word);
  });

  it.each(NAMED)('"%s" vira a ação de cada tarefa na aba Tarefas', (_name, { text, open, actions }) => {
    render(<SpecTasks spec="SPEC-001" tasks={open.tasks} />);
    const cells = Array.from(document.querySelectorAll('td[data-label="Pendência"]')).map((cell) => cell.textContent ?? '');
    expect(cells.sort()).toEqual([...actions].sort());
    if (text !== 'aguarda o agente') expect(screen.queryByText(text)).toBeNull();
  });

  it.each(NAMED)('"%s" vira a ação do cartão de cada tarefa no Quadro', async (_name, { text, open, card }) => {
    serve(open);
    render(<WorkPage params={{ ...DEFAULT_WORK_PARAMS, view: 'quadro', level: 'tarefas' }} version={0} />);
    await screen.findAllByRole('link', { name: /Tarefa TASK-01/ });
    for (const action of new Set(card)) expect(screen.getAllByText(action)).toHaveLength(countOf(card, action));
    expect(screen.queryByText(text)).toBeNull();
    expect(screen.queryByText('—')).toBeNull();
  });
});
