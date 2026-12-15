import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { DEFAULT_WORK_PARAMS } from '../../shared/work-address';
import { WorkBoard } from './work-board';
import type { Work, WorkRow } from './work-rows';

afterEach(cleanup);

const row = (id: string, status: string, level: 'spec' | 'task' = 'task'): WorkRow => ({
  key: `${level}${id}`,
  level,
  id,
  title: `Título ${id}`,
  detail: [],
  status,
  statusLabel: status,
  tone: 'neutral',
  parent: null,
  done: 0,
  total: 1,
  href: `/x/${id}`,
  depth: 0,
  hasChildren: false,
  archived: false,
  pendency: '',
  wave: '',
  persona: '',
});
const work = (rows: WorkRow[]): Work => ({ roots: rows, childrenOf: () => [], list: rows, specs: 1, tasks: rows.length });
const TASK_PARAMS = { ...DEFAULT_WORK_PARAMS, level: 'tarefas' as const };
const headings = () => screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);
const TASK_STATUSES = ['blocked', 'awaiting_review', 'pending', 'executed', 'in_progress', 'validating', 'queued', 'approved', 'done', 'cancelled'];

describe('WorkBoard', () => {
  it('um cartão por item, em colunas pelo status na ordem de urgência', () => {
    const rows = [row('a', 'done'), row('b', 'blocked'), row('c', 'pending'), row('d', 'awaiting_review')];
    render(<WorkBoard work={work(rows)} params={TASK_PARAMS} />);
    expect(headings()).toEqual(['Bloqueadas (1)', 'Aguardando conferência (1)', 'Aguardando aprovação (1)', 'Concluídas (1)']);
    const items = screen.getAllByRole('listitem');
    expect(items).toHaveLength(4);
    expect(screen.getByRole('link', { name: /Título a/ }).getAttribute('href')).toBe('/x/a');
    expect(screen.getByRole('link', { name: /Título d/ }).getAttribute('href')).toBe('/x/d');
  });

  it('no nível Specs as colunas são as dos status de spec', () => {
    const rows = [row('s1', 'planned', 'spec'), row('s2', 'refined', 'spec'), row('s3', 'draft', 'spec')];
    render(<WorkBoard work={work(rows)} params={DEFAULT_WORK_PARAMS} />);
    expect(headings()).toEqual(['Aguardando aprovação (1)', 'Planejadas (1)', 'Rascunhos (1)']);
  });

  it('as colunas vazias somem e são listadas numa frase abaixo', () => {
    const rows = [row('a', 'done'), row('b', 'blocked'), row('c', 'pending'), row('d', 'awaiting_review')];
    render(<WorkBoard work={work(rows)} params={TASK_PARAMS} />);
    expect(screen.getAllByText('Sem itens: Prontas para finalizar, Em execução, Validando, Na fila, Aprovadas, Canceladas.')).toHaveLength(1);
    expect(screen.queryByRole('heading', { name: /Aprovadas/ })).toBeNull();
  });

  it('sem coluna vazia a frase das colunas vazias não existe', () => {
    render(<WorkBoard work={work(TASK_STATUSES.map((status, index) => row(`x${String(index)}`, status)))} params={TASK_PARAMS} />);
    expect(screen.queryByText(/Sem itens/)).toBeNull();
    expect(headings()).toHaveLength(TASK_STATUSES.length);
  });

  it('a coluna mostra 30 cartões e leva à Lista', () => {
    const rows = Array.from({ length: 31 }, (_, index) => row(`t${String(index)}`, 'pending'));
    render(<WorkBoard work={work(rows)} params={TASK_PARAMS} />);
    expect(within(screen.getByRole('list', { name: 'Aguardando aprovação' })).getAllByRole('listitem')).toHaveLength(30);
    expect(screen.getByRole('link', { name: 'Ver todas (31) na Lista' }).getAttribute('href')).toBe('/trabalho?vista=lista&nivel=tarefas');
  });

  it('com 30 cartões na coluna não aparece o link para a Lista', () => {
    const rows = Array.from({ length: 30 }, (_, index) => row(`t${String(index)}`, 'pending'));
    render(<WorkBoard work={work(rows)} params={TASK_PARAMS} />);
    expect(within(screen.getByRole('list', { name: 'Aguardando aprovação' })).getAllByRole('listitem')).toHaveLength(30);
    expect(screen.queryByRole('link', { name: /Ver todas/ })).toBeNull();
  });
});
