import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { taskAction } from '../../shared/attention';
import { DEFAULT_WORK_PARAMS } from '../../shared/work-address';
import { WorkBoard } from './work-board';
import css from './work-board.module.css?raw';
import type { Work, WorkRow } from './work-rows';

afterEach(cleanup);

const row = (id: string, status: string, level: 'spec' | 'task' = 'task', over: Partial<WorkRow> = {}): WorkRow => ({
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
  ...over,
});
const work = (rows: WorkRow[]): Work => ({ roots: rows, childrenOf: () => [], list: rows, specs: 1, tasks: rows.length });
const TASK_PARAMS = { ...DEFAULT_WORK_PARAMS, level: 'tarefas' as const };
const headings = () => screen.getAllByRole('heading', { level: 2 }).map((heading) => `${heading.children[0].textContent ?? ''} (${heading.children[1].textContent ?? ''})`);
const card = (id: string) => screen.getByRole('link', { name: new RegExp(`Título ${id}`) });
const TASK_STATUSES = ['blocked', 'awaiting_review', 'pending', 'executed', 'in_progress', 'validating', 'queued', 'approved', 'done', 'cancelled'];

describe('WorkBoard', () => {
  it('um cartão por item, em colunas pelo status na ordem de urgência', () => {
    const rows = [row('a', 'done'), row('b', 'blocked'), row('c', 'pending'), row('d', 'awaiting_review')];
    render(<WorkBoard work={work(rows)} params={TASK_PARAMS} />);
    expect(headings()).toEqual(['Bloqueadas (1)', 'Aguardando conferência (1)', 'Aguardando aprovação (1)', 'Concluídas (1)']);
    expect(screen.getAllByRole('listitem')).toHaveLength(4);
    expect(screen.getByRole('link', { name: /Título a/ }).getAttribute('href')).toBe('/x/a');
    expect(screen.getByRole('link', { name: /Título d/ }).getAttribute('href')).toBe('/x/d');
  });

  it('no nível Specs as colunas são as dos status de spec', () => {
    const rows = [row('s1', 'planned', 'spec'), row('s2', 'refined', 'spec'), row('s3', 'draft', 'spec')];
    render(<WorkBoard work={work(rows)} params={DEFAULT_WORK_PARAMS} />);
    expect(headings()).toEqual(['Aguardando aprovação (1)', 'Planejadas (1)', 'Rascunhos (1)']);
  });

  it('cada coluna tem o nome, a contagem num selo e o fundo próprio', () => {
    render(<WorkBoard work={work([row('p1', 'pending'), row('p2', 'pending'), row('d1', 'done')])} params={TASK_PARAMS} />);
    const first = screen.getAllByRole('heading', { level: 2 })[0];
    expect(first.children[0].textContent).toBe('Aguardando aprovação');
    expect(first.children[1].textContent).toBe('2');
    expect(css).toMatch(/\.column \{[^}]*flex: 0 0 260px;[^}]*background: var\(--surface-muted\);/);
  });

  it('o cartão de tarefa mostra o ID da spec e o da tarefa, a onda e o título, sem o selo do nível', () => {
    render(<WorkBoard work={work([row('TASK-01', 'pending', 'task', { parent: 'SPEC-007', wave: '3', action: taskAction({ status: 'pending' }) })])} params={TASK_PARAMS} />);
    const link = card('TASK-01');
    expect(link.textContent).toBe('SPEC-007 · TASK-01onda 3Título TASK-01Aprovar tarefa');
    expect(within(link).queryByText('Tarefa')).toBeNull();
  });

  it('a ação do cartão tem o texto e a cor da tabela de ações', () => {
    const rows = [
      row('blk', 'blocked', 'task', { action: taskAction({ status: 'blocked' }) }),
      row('rev', 'awaiting_review', 'task', { action: taskAction({ status: 'awaiting_review', pending_reviews: 3 }) }),
      row('apr', 'pending', 'task', { action: taskAction({ status: 'pending' }) }),
      row('fin', 'executed', 'task', { action: taskAction({ status: 'executed' }) }),
    ];
    render(<WorkBoard work={work(rows)} params={TASK_PARAMS} />);
    expect(screen.getByText('Destravar').className).toMatch(/danger/);
    expect(screen.getByText('Conferir 3 evidências').className).toMatch(/primary/);
    expect(screen.getByText('Aprovar tarefa').className).toMatch(/primary/);
    expect(screen.getByText('Finalizar tarefa').className).toMatch(/primary/);
  });

  it('o cartão sem nada à espera do usuário fica sem texto de ação', () => {
    const rows = [
      row('esp', 'awaiting_review', 'task', { parent: 'SPEC-001', wave: '1', action: taskAction({ status: 'awaiting_review', pending_reviews: 0 }) }),
      row('exe', 'in_progress', 'task', { parent: 'SPEC-001', wave: '1', action: taskAction({ status: 'in_progress' }) }),
      row('fim', 'done', 'task', { parent: 'SPEC-001', wave: '1', action: taskAction({ status: 'done' }) }),
      row('sem', 'queued'),
    ];
    render(<WorkBoard work={work(rows)} params={TASK_PARAMS} />);
    for (const id of ['esp', 'exe', 'fim']) expect(card(id).textContent).toBe(`SPEC-001 · ${id}onda 1Título ${id}`);
    expect(card('sem').textContent).toBe('semTítulo sem');
    expect(screen.queryByText('aguarda o agente')).toBeNull();
    expect(screen.queryByText('—')).toBeNull();
  });

  it('o cartão de spec mostra o ID, o anel com n/m, o título e a pendência colorida', () => {
    const rows = [
      row('SPEC-009', 'refined', 'spec', { done: 1, total: 3, pendency: '1 aprovação', pendencyTone: 'primary' }),
      row('SPEC-010', 'planned', 'spec', { done: 0, total: 2, pendency: '1 bloqueada', pendencyTone: 'danger' }),
    ];
    render(<WorkBoard work={work(rows)} params={DEFAULT_WORK_PARAMS} />);
    const first = card('SPEC-009');
    expect(first.textContent).toContain('SPEC-009');
    expect(within(first).getByText('1/3')).toBeTruthy();
    expect(first.querySelector('[title="1 de 3 concluídas"]')).toBeTruthy();
    expect(within(first).getByText('1 aprovação').className).toMatch(/primary/);
    expect(within(card('SPEC-010')).getByText('1 bloqueada').className).toMatch(/danger/);
  });

  it('CT-13: o cartão da spec archived não repete o selo e o da cancelled mantém', () => {
    render(<WorkBoard work={work([row('SPEC-009', 'archived', 'spec', { archived: true }), row('SPEC-010', 'cancelled', 'spec', { archived: true })])} params={DEFAULT_WORK_PARAMS} />);
    expect(within(card('SPEC-009')).queryByText('Arquivada')).toBeNull();
    expect(within(card('SPEC-010')).getByText('Arquivada')).toBeTruthy();
  });

  it('a spec sem pendência do usuário fica sem texto de pendência', () => {
    const rows = [
      row('SPEC-011', 'planned', 'spec', { total: 0, pendency: '2 em execução', pendencyTone: 'muted' }),
      row('SPEC-012', 'planned', 'spec', { done: 0, total: 2, pendency: 'aguarda o agente', pendencyTone: 'muted' }),
      row('SPEC-013', 'planned', 'spec', { total: 0 }),
    ];
    render(<WorkBoard work={work(rows)} params={DEFAULT_WORK_PARAMS} />);
    expect(screen.queryByText('2 em execução')).toBeNull();
    expect(screen.queryByText('aguarda o agente')).toBeNull();
    expect(card('SPEC-011').querySelector('[title$="concluídas"]')).toBeNull();
    expect(within(card('SPEC-012')).getByText('0/2')).toBeTruthy();
    expect(card('SPEC-013').textContent).toBe('SPEC-013Título SPEC-013');
  });

  it('as colunas vazias somem e são listadas numa frase abaixo', () => {
    const rows = [row('a', 'done'), row('b', 'blocked'), row('c', 'pending'), row('d', 'awaiting_review')];
    render(<WorkBoard work={work(rows)} params={TASK_PARAMS} />);
    expect(screen.getAllByText('Colunas vazias: Prontas para finalizar, Em execução, Validando, Na fila, Aprovadas, Canceladas.')).toHaveLength(1);
    expect(screen.queryByRole('heading', { name: /Aprovadas/ })).toBeNull();
  });

  it('sem coluna vazia a frase das colunas vazias não existe', () => {
    render(<WorkBoard work={work(TASK_STATUSES.map((status, index) => row(`x${String(index)}`, status)))} params={TASK_PARAMS} />);
    expect(screen.queryByText(/Colunas vazias/)).toBeNull();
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

  it('em 400 px as colunas continuam lado a lado e só o quadro rola', () => {
    expect(css).toMatch(/\.board \{[^}]*display: flex;[^}]*overflow-x: auto;/);
    expect(css).toMatch(/@media \(max-width: 720px\) \{\s*\.column \{ flex-basis: 78vw; \}\s*\}/);
    expect(css).not.toMatch(/@media[\s\S]*(flex-direction|display):/);
  });
});
