import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import type { Route } from '../shared/router';
import { DEFAULT_WORK_PARAMS } from '../shared/work-address';
import { lineageItems } from './lineage';
import { LineageTrail } from './lineage-trail';

afterEach(cleanup);

const SPECS = [{ meta: { id: 'SPEC-003', parent: 'PRJ-001' } }, { meta: { id: 'SPEC-004' } }];
const TASK_ROUTE: Route = { page: 'task', spec: 'SPEC-003', task: 'TASK-02' };

const labels = (route: Route) => lineageItems(route, SPECS).map((item) => item.label);
const hrefs = (route: Route) => lineageItems(route, SPECS).map((item) => item.href);
const levels = (route: Route) => lineageItems(route, SPECS).map((item) => item.level);

describe('lineageItems', () => {
  it('tarefa de spec de projeto: Início, Trabalho, PRJ-001, SPEC-003 e TASK-02', () => {
    expect(labels(TASK_ROUTE)).toEqual(['Início', 'Trabalho', 'PRJ-001', 'SPEC-003', 'TASK-02']);
    expect(hrefs(TASK_ROUTE)).toEqual(['/', '/trabalho', '/projetos/PRJ-001', '/specs/SPEC-003', undefined]);
    expect(levels(TASK_ROUTE)).toEqual([undefined, undefined, 'project', 'spec', 'task']);
  });

  it('tarefa de spec avulsa: Início, Trabalho, SPEC-004 e TASK-01', () => {
    expect(labels({ page: 'task', spec: 'SPEC-004', task: 'TASK-01' })).toEqual(['Início', 'Trabalho', 'SPEC-004', 'TASK-01']);
  });

  it('subtarefa de spec: o caminho passa pela tarefa', () => {
    const route: Route = { page: 'subtask', spec: 'SPEC-003', task: 'TASK-02', subtask: 'SUB-01' };
    expect(labels(route)).toEqual(['Início', 'Trabalho', 'PRJ-001', 'SPEC-003', 'TASK-02', 'SUB-01']);
    expect(hrefs(route)).toEqual(['/', '/trabalho', '/projetos/PRJ-001', '/specs/SPEC-003', '/tarefas/SPEC-003/TASK-02', undefined]);
    expect(levels(route)).toEqual([undefined, undefined, 'project', 'spec', 'task', 'subtask']);
  });

  it('subtarefa de avulsa: o caminho passa pela tarefa avulsa', () => {
    const route: Route = { page: 'subtask', spec: null, task: 'QT-001', subtask: 'SUB-01' };
    expect(labels(route)).toEqual(['Início', 'Trabalho', 'QT-001', 'SUB-01']);
    expect(hrefs(route)).toEqual(['/', '/trabalho', '/tarefas/QT-001', undefined]);
    expect(levels(route)).toEqual([undefined, undefined, 'task', 'subtask']);
  });

  it('história: spec, história e o caminho até o início', () => {
    const route: Route = { page: 'story', spec: 'SPEC-003', story: 'STO-01' };
    expect(labels(route)).toEqual(['Início', 'Trabalho', 'PRJ-001', 'SPEC-003', 'STO-01']);
    expect(hrefs(route)).toEqual(['/', '/trabalho', '/projetos/PRJ-001', '/specs/SPEC-003', undefined]);
    expect(levels(route)).toEqual([undefined, undefined, 'project', 'spec', 'story']);
  });

  it('spec de projeto: o último elo é a spec e não tem href', () => {
    const route: Route = { page: 'spec', id: 'SPEC-003', view: 'documento' };
    expect(labels(route)).toEqual(['Início', 'Trabalho', 'PRJ-001', 'SPEC-003']);
    expect(hrefs(route)).toEqual(['/', '/trabalho', '/projetos/PRJ-001', undefined]);
  });

  it('plano da spec: a spec leva link e o último elo é Plano', () => {
    const route: Route = { page: 'spec', id: 'SPEC-003', view: 'plano' };
    expect(labels(route)).toEqual(['Início', 'Trabalho', 'PRJ-001', 'SPEC-003', 'Plano']);
    expect(hrefs(route)).toEqual(['/', '/trabalho', '/projetos/PRJ-001', '/specs/SPEC-003', undefined]);
  });

  it('projeto: Início, Trabalho e PRJ-001 sem link', () => {
    const route: Route = { page: 'project', id: 'PRJ-001' };
    expect(labels(route)).toEqual(['Início', 'Trabalho', 'PRJ-001']);
    expect(hrefs(route)).toEqual(['/', '/trabalho', undefined]);
    expect(levels(route)).toEqual([undefined, undefined, 'project']);
  });

  it('lista de specs: Início, Trabalho com link e Specs sem link', () => {
    expect(labels({ page: 'specs' })).toEqual(['Início', 'Trabalho', 'Specs']);
    expect(hrefs({ page: 'specs' })).toEqual(['/', '/trabalho', undefined]);
  });

  it('trabalho: Início com link e Trabalho atual', () => {
    for (const route of [{ page: 'projects' }, { page: 'work', params: DEFAULT_WORK_PARAMS }] as Route[]) {
      expect(labels(route)).toEqual(['Início', 'Trabalho']);
      expect(hrefs(route)).toEqual(['/', undefined]);
    }
  });

  it('para você: um elo só, sem link', () => {
    expect(labels({ page: 'dashboard' })).toEqual(['Início']);
    expect(hrefs({ page: 'dashboard' })).toEqual([undefined]);
  });

  it('configurações: um elo só, sem link', () => {
    expect(labels({ page: 'settings' })).toEqual(['Configurações']);
    expect(hrefs({ page: 'settings' })).toEqual([undefined]);
  });

  it('endereço desconhecido: Início com link e Não encontrada sem link', () => {
    expect(labels({ page: 'missing' })).toEqual(['Início', 'Não encontrada']);
    expect(hrefs({ page: 'missing' })).toEqual(['/', undefined]);
  });
});

describe('LineageTrail', () => {
  it('a trilha desenhada tem link até o pai e o item atual sem link', () => {
    render(<LineageTrail items={lineageItems(TASK_ROUTE, SPECS)} />);
    expect(screen.getByRole('link', { name: /SPEC-003/ }).getAttribute('href')).toBe('/specs/SPEC-003');
    const current = screen.getByText('TASK-02');
    expect(current.getAttribute('aria-current')).toBe('page');
    expect(current.closest('a')).toBeNull();
  });

  it('a palavra do nível aparece acima do elo', () => {
    render(<LineageTrail items={lineageItems(TASK_ROUTE, SPECS)} />);
    const link = screen.getByRole('link', { name: /PRJ-001/ });
    expect(within(link).getByText('Projeto')).toBeTruthy();
    expect(screen.getByText('Spec')).toBeTruthy();
  });

  const FIVE = ['A', 'B', 'C', 'D', 'E'].map((label, index) => ({
    id: label,
    label,
    href: index < 4 ? `/${label}` : undefined,
  }));

  it('no modo largo os cinco elos aparecem, sem o botão Mais níveis', () => {
    render(<LineageTrail items={FIVE} />);
    for (const label of ['A', 'B', 'C', 'D', 'E']) expect(screen.getByText(label)).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Mais níveis' })).toBeNull();
  });

  it('no modo estreito ficam o pai e o item atual e o resto vai para o botão Mais níveis', async () => {
    const user = userEvent.setup();
    render(<LineageTrail items={FIVE} compact />);
    expect(screen.getByText('D')).toBeTruthy();
    expect(screen.getByText('E')).toBeTruthy();
    for (const label of ['A', 'B', 'C']) expect(screen.queryByText(label)).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Mais níveis' }));
    for (const label of ['A', 'B', 'C']) expect(screen.getByRole('link', { name: label }).getAttribute('href')).toBe(`/${label}`);
  });

  it('clicar num elo navega sem recarregar', async () => {
    const user = userEvent.setup();
    history.replaceState(null, '', '/');
    render(<LineageTrail items={lineageItems(TASK_ROUTE, SPECS)} />);
    await user.click(screen.getByRole('link', { name: /SPEC-003/ }));
    expect(location.pathname).toBe('/specs/SPEC-003');
  });
});
