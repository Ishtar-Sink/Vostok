import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Overview } from '../../shared/api';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import css from './work-frame.module.css?raw';
import { overview, projects, task } from './work-fixture';
import { WorkBoard } from './work-board';
import { buildWork, type Work, type WorkRow } from './work-rows';
import { WorkList, WorkTree } from './work-views';

afterEach(cleanup);

const build = (over: Partial<WorkParams> = {}) => buildWork(projects, overview, { ...DEFAULT_WORK_PARAMS, ...over });
const TASKS = ['TASK-01', 'TASK-02', 'TASK-03'];
const headers = () => screen.getAllByRole('columnheader').map((header) => header.textContent);
const rowsOf = (count: number): WorkRow[] =>
  Array.from({ length: count }, (_, index) => ({ key: `k${String(index)}`, level: 'task', id: `TASK-${String(index)}`, title: 't', detail: [], status: 'approved', statusLabel: 'aprovada', tone: 'neutral', parent: 'SPEC-001', done: 0, total: 1, href: '/', depth: 0, hasChildren: false, archived: false, pendency: '', wave: '1', persona: 'dev' }));
const bigWork = (count: number): Work => ({ roots: rowsOf(count), childrenOf: () => [], list: rowsOf(count), specs: 1, tasks: count });

describe('vistas do Trabalho', () => {
  it('a Árvore abre o projeto e fecha as tarefas no nível Specs', () => {
    render(<WorkTree work={build()} expandSpecs={false} />);
    expect(screen.getByText('PRJ-001')).toBeTruthy();
    expect(screen.getByText('SPEC-001')).toBeTruthy();
    expect(screen.queryByText('TASK-01')).toBeNull();
    fireEvent.click(screen.getByText('Título SPEC-001'));
    for (const id of TASKS) expect(screen.getByText(id)).toBeTruthy();
  });

  it('a Árvore abre as specs no nível Tarefas', () => {
    render(<WorkTree work={build({ level: 'tarefas' })} expandSpecs />);
    expect(screen.getByText('TASK-01')).toBeTruthy();
    fireEvent.click(screen.getByText('Título SPEC-001'));
    expect(screen.queryByText('TASK-01')).toBeNull();
  });

  it('a Lista tem uma linha por item do nível', () => {
    render(<WorkList work={build()} />);
    const body = () => within(screen.getAllByRole('rowgroup').at(-1) as HTMLElement);
    expect(body().getAllByRole('row')).toHaveLength(1);
    expect(body().getByText('SPEC-001')).toBeTruthy();
    cleanup();
    render(<WorkList work={build({ level: 'tarefas' })} />);
    for (const id of TASKS) expect(screen.getByText(id)).toBeTruthy();
    expect(screen.getAllByRole('link', { name: 'SPEC-001' })).toHaveLength(3);
  });

  it('a Árvore e a Lista mostram os mesmos itens', () => {
    const work = build({ level: 'tarefas' });
    for (const view of [<WorkTree key="a" work={work} expandSpecs />, <WorkList key="b" work={work} />]) {
      render(view);
      for (const id of TASKS) expect(screen.getAllByText(id).length).toBeGreaterThan(0);
      cleanup();
    }
  });

  it('a Árvore e a Lista têm as colunas Item, Status, Progresso e Pendência', () => {
    render(<WorkTree work={build()} expandSpecs={false} />);
    expect(headers()).toEqual(['Item', 'Status', 'Progresso', 'Pendência', 'Abrir']);
    cleanup();
    render(<WorkList work={build()} />);
    expect(headers()).toEqual(['Item', 'Status', 'Progresso', 'Pendência', 'Abrir']);
  });

  it('a Lista do nível Tarefas acrescenta Onda e Persona ordenáveis', () => {
    render(<WorkList work={build({ level: 'tarefas' })} />);
    expect(headers()).toEqual(['Item', 'Status', 'Progresso', 'Pendência', 'Onda', 'Persona', 'Abrir']);
    const onda = () => screen.getByRole('columnheader', { name: 'Onda' }).getAttribute('aria-sort');
    fireEvent.click(screen.getByRole('button', { name: 'Onda' }));
    expect(onda()).toBe('ascending');
    fireEvent.click(screen.getByRole('button', { name: 'Onda' }));
    expect(onda()).toBe('descending');
    fireEvent.click(screen.getByRole('button', { name: 'Onda' }));
    expect(onda()).toBe('none');
    fireEvent.click(screen.getByRole('button', { name: 'Persona' }));
    const primeira = screen.getAllByRole('row')[1];
    expect(primeira.textContent).toContain('TASK-03');
  });

  it('a Lista escreve o pai na linha', () => {
    render(<WorkList work={build({ level: 'tarefas' })} />);
    expect(screen.getAllByRole('link', { name: 'SPEC-001' })).toHaveLength(3);
  });

  it('a Pendência usa as palavras do Início', () => {
    render(<WorkList work={build({ level: 'tarefas' })} />);
    expect(screen.getAllByText('1 bloqueada')).toHaveLength(1);
  });

  it('a Lista mostra 300 linhas e pede a busca ou um filtro', () => {
    render(<WorkList work={bigWork(301)} />);
    expect(within(screen.getAllByRole('rowgroup').at(-1) as HTMLElement).getAllByRole('row')).toHaveLength(300);
    expect(screen.getByText('Mostrando 300 de 301 linhas. Use a busca ou um filtro para ver o resto.')).toBeTruthy();
    cleanup();
    render(<WorkList work={bigWork(300)} />);
    expect(screen.queryByText(/Mostrando/)).toBeNull();
  });

  it('as três vistas mostram o selo Arquivada na spec e na tarefa arquivadas', () => {
    const archivedOverview: Overview = { ...overview, archived: [{ ...overview.archived[0], tasks: [task('TASK-01', 'done')] }, overview.archived[1]] };
    const archivedBuild = (over: Partial<WorkParams>) => buildWork(projects, archivedOverview, { ...DEFAULT_WORK_PARAMS, state: 'arquivadas', ...over });
    render(<WorkList work={archivedBuild({})} />);
    expect(screen.getAllByText('Arquivada')).toHaveLength(2);
    cleanup();
    render(<WorkTree work={archivedBuild({ level: 'tarefas' })} expandSpecs />);
    expect(screen.getAllByText('Arquivada').length).toBeGreaterThanOrEqual(3);
    cleanup();
    render(<WorkBoard work={archivedBuild({})} params={{ ...DEFAULT_WORK_PARAMS, state: 'arquivadas' }} />);
    expect(screen.getAllByText('Arquivada')).toHaveLength(2);
  });

  it('a Árvore também limita a 300 linhas', () => {
    render(<WorkTree work={bigWork(301)} expandSpecs={false} />);
    expect(screen.getByText('Mostrando 300 de 301 linhas. Use a busca ou um filtro para ver o resto.')).toBeTruthy();
    cleanup();
    render(<WorkTree work={bigWork(300)} expandSpecs={false} />);
    expect(screen.queryByText(/Mostrando/)).toBeNull();
  });
});

describe('linhas do Trabalho', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    history.replaceState(null, '', '/');
  });

  const rowOf = (text: string) => screen.getByText(text).closest('tr') as HTMLElement;

  it('o título não é link e a linha da spec não tem a seta', () => {
    render(<WorkTree work={build()} expandSpecs={false} />);
    expect(screen.queryByRole('link', { name: 'Título SPEC-001' })).toBeNull();
    expect(screen.queryByRole('button', { name: /filhos de SPEC-001/ })).toBeNull();
    expect(screen.getByRole('button', { name: 'Fechar os filhos de PRJ-001' })).toBeTruthy();
  });

  it('a linha com filhos abre e fecha pelo clique, por Enter e por espaço', () => {
    render(<WorkTree work={build()} expandSpecs={false} />);
    expect(rowOf('Título SPEC-001').getAttribute('aria-expanded')).toBe('false');
    fireEvent.click(screen.getByText('Título SPEC-001'));
    expect(screen.getByText('TASK-01')).toBeTruthy();
    expect(rowOf('Título SPEC-001').getAttribute('aria-expanded')).toBe('true');
    fireEvent.keyDown(rowOf('Título SPEC-001'), { key: 'Enter' });
    expect(screen.queryByText('TASK-01')).toBeNull();
    fireEvent.keyDown(rowOf('Título SPEC-001'), { key: ' ' });
    expect(screen.getByText('TASK-01')).toBeTruthy();
    expect(window.location.pathname).toBe('/');
  });

  it('a linha sem filhos abre o detalhe pelo clique e por Enter', () => {
    render(<WorkTree work={build({ level: 'tarefas' })} expandSpecs />);
    fireEvent.click(screen.getByText('Tarefa TASK-01'));
    expect(window.location.pathname).toBe('/tarefas/SPEC-001/TASK-01');
    history.replaceState(null, '', '/');
    fireEvent.keyDown(rowOf('Tarefa TASK-02'), { key: 'Enter' });
    expect(window.location.pathname).toBe('/tarefas/SPEC-001/TASK-02');
    cleanup();
    render(<WorkList work={build()} />);
    fireEvent.click(screen.getByText('Título SPEC-001'));
    expect(window.location.pathname).toBe('/specs/SPEC-001');
  });

  it('com texto selecionado o clique não navega nem abre a linha', () => {
    vi.spyOn(window, 'getSelection').mockReturnValue({ toString: () => 'SPEC' } as unknown as Selection);
    render(<WorkTree work={build()} expandSpecs={false} />);
    fireEvent.click(screen.getByText('Título SPEC-001'));
    expect(screen.queryByText('TASK-01')).toBeNull();
    cleanup();
    render(<WorkList work={build({ level: 'tarefas' })} />);
    fireEvent.click(screen.getByText('Tarefa TASK-01'));
    expect(window.location.pathname).toBe('/');
  });

  it('a última coluna é o link Abrir de cada linha', () => {
    render(<WorkList work={build({ level: 'tarefas' })} />);
    expect(screen.getAllByRole('link', { name: /^Abrir TASK-/ })).toHaveLength(3);
    expect(screen.getByRole('link', { name: 'Abrir TASK-01' }).getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-01');
    for (const row of within(screen.getAllByRole('rowgroup').at(-1) as HTMLElement).getAllByRole('row')) {
      expect(row.lastElementChild?.querySelector('a')?.textContent).toBe('Abrir');
    }
    cleanup();
    render(<WorkTree work={build()} expandSpecs={false} />);
    fireEvent.click(screen.getByRole('link', { name: 'Abrir SPEC-001' }));
    expect(window.location.pathname).toBe('/specs/SPEC-001');
    expect(screen.queryByText('TASK-01')).toBeNull();
  });

  it('a Lista do nível Tarefas tem larguras próprias, que somam até 966 px', () => {
    const { container } = render(<WorkList work={build({ level: 'tarefas' })} />);
    const widths = [...container.querySelectorAll('col')].map((col) => Number.parseInt(col.style.width, 10));
    expect(widths).toEqual([332, 138, 84, 92, 60, 119, 140]);
    expect(widths.reduce((sum, width) => sum + width, 0)).toBeLessThanOrEqual(966);
  });

  it('o Abrir tem a altura da linha, sem cantos, degradê ao passar o mouse e faixa de 44 px no celular', () => {
    expect(css).toMatch(/\.open \{[^}]*position: absolute; inset: 0;[^}]*border-radius: 0;/);
    expect(css).toMatch(/\.open:hover \{ background: linear-gradient\(to right, transparent, var\(--primary-soft\)\); \}/);
    expect(css).toMatch(/td:has\(> \.open\) \{[^}]*min-width: 140px;/);
    expect(css).toMatch(/@media \(max-width: 720px\) \{[\s\S]*td:has\(> \.open\) \{[^}]*width: 44px; min-width: 0;/);
  });
});
