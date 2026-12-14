import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { overview, projects } from './work-fixture';
import { buildWork, type Work, type WorkRow } from './work-rows';
import { WorkCards, WorkList, WorkTree } from './work-views';

afterEach(cleanup);

const build = (over: Partial<WorkParams> = {}) => buildWork(projects, overview, { ...DEFAULT_WORK_PARAMS, ...over });
const TASKS = ['TASK-01', 'TASK-02', 'TASK-03'];
const headers = () => screen.getAllByRole('columnheader').map((header) => header.textContent);
const rowsOf = (count: number): WorkRow[] =>
  Array.from({ length: count }, (_, index) => ({ key: `k${String(index)}`, level: 'task', id: `TASK-${String(index)}`, title: 't', detail: [], status: 'approved', statusLabel: 'aprovada', tone: 'neutral', parent: 'SPEC-001', done: 0, total: 1, href: '/', depth: 0, hasChildren: false, pendency: '', wave: '1', persona: 'dev' }));
const bigWork = (count: number): Work => ({ roots: rowsOf(count), childrenOf: () => [], list: rowsOf(count), specs: 1, tasks: count });

describe('vistas do Trabalho', () => {
  it('a Árvore abre o projeto e fecha as tarefas no nível Specs', () => {
    render(<WorkTree work={build()} expandSpecs={false} />);
    expect(screen.getByText('PRJ-001')).toBeTruthy();
    expect(screen.getByText('SPEC-001')).toBeTruthy();
    expect(screen.queryByText('TASK-01')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Abrir os filhos de SPEC-001' }));
    for (const id of TASKS) expect(screen.getByText(id)).toBeTruthy();
  });

  it('a Árvore abre as specs no nível Tarefas', () => {
    render(<WorkTree work={build({ level: 'tarefas' })} expandSpecs />);
    expect(screen.getByText('TASK-01')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Fechar os filhos de SPEC-001' }));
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

  it('o Quadro tem um cartão por item, com o link do item', () => {
    const work = build();
    render(<WorkCards work={work} />);
    expect(screen.getAllByRole('listitem')).toHaveLength(work.list.length);
    expect(screen.getByRole('link', { name: /SPEC-001/ }).getAttribute('href')).toBe('/specs/SPEC-001');
  });

  it('as três vistas mostram os mesmos itens', () => {
    const work = build({ level: 'tarefas' });
    for (const view of [<WorkTree key="a" work={work} expandSpecs />, <WorkList key="b" work={work} />, <WorkCards key="c" work={work} />]) {
      render(view);
      for (const id of TASKS) expect(screen.getAllByText(id).length).toBeGreaterThan(0);
      cleanup();
    }
  });

  it('a Árvore e a Lista têm as colunas Item, Status, Progresso e Pendência', () => {
    render(<WorkTree work={build()} expandSpecs={false} />);
    expect(headers()).toEqual(['Item', 'Status', 'Progresso', 'Pendência']);
    cleanup();
    render(<WorkList work={build()} />);
    expect(headers()).toEqual(['Item', 'Status', 'Progresso', 'Pendência']);
  });

  it('a Lista do nível Tarefas acrescenta Onda e Persona ordenáveis', () => {
    render(<WorkList work={build({ level: 'tarefas' })} />);
    expect(headers()).toEqual(['Item', 'Status', 'Progresso', 'Pendência', 'Onda', 'Persona']);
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

  it('a Árvore também limita a 300 linhas', () => {
    render(<WorkTree work={bigWork(301)} expandSpecs={false} />);
    expect(screen.getByText('Mostrando 300 de 301 linhas. Use a busca ou um filtro para ver o resto.')).toBeTruthy();
    cleanup();
    render(<WorkTree work={bigWork(300)} expandSpecs={false} />);
    expect(screen.queryByText(/Mostrando/)).toBeNull();
  });
});
