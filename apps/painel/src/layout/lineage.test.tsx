import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import type { Route } from '../shared/router';
import { lineageItems } from './lineage';
import { LineageTrail } from './lineage-trail';

afterEach(cleanup);

const SPECS = [{ meta: { id: 'SPEC-003', parent: 'PRJ-001' } }, { meta: { id: 'SPEC-004' } }];
const TASK_ROUTE: Route = { page: 'task', spec: 'SPEC-003', task: 'TASK-02' };

const labels = (route: Route) => lineageItems(route, SPECS).map((item) => item.label);
const hrefs = (route: Route) => lineageItems(route, SPECS).map((item) => item.href);

describe('lineageItems', () => {
  it('tarefa de spec de projeto: Trabalho, PRJ-001, SPEC-003 e TASK-02', () => {
    expect(labels(TASK_ROUTE)).toEqual(['Trabalho', 'PRJ-001', 'SPEC-003', 'TASK-02']);
    expect(hrefs(TASK_ROUTE)).toEqual(['/projetos', '/projetos/PRJ-001', '/specs/SPEC-003', undefined]);
  });

  it('tarefa de spec avulsa: Trabalho, SPEC-004 e TASK-01', () => {
    expect(labels({ page: 'task', spec: 'SPEC-004', task: 'TASK-01' })).toEqual(['Trabalho', 'SPEC-004', 'TASK-01']);
  });

  it('spec de projeto: o último elo é a spec e não tem href', () => {
    const route: Route = { page: 'spec', id: 'SPEC-003', view: 'documento' };
    expect(labels(route)).toEqual(['Trabalho', 'PRJ-001', 'SPEC-003']);
    expect(hrefs(route)).toEqual(['/projetos', '/projetos/PRJ-001', undefined]);
  });

  it('plano da spec: a spec leva link e o último elo é Plano', () => {
    const route: Route = { page: 'spec', id: 'SPEC-003', view: 'plano' };
    expect(labels(route)).toEqual(['Trabalho', 'PRJ-001', 'SPEC-003', 'Plano']);
    expect(hrefs(route)).toEqual(['/projetos', '/projetos/PRJ-001', '/specs/SPEC-003', undefined]);
  });

  it('projeto: Trabalho com link e PRJ-001 sem link', () => {
    const route: Route = { page: 'project', id: 'PRJ-001' };
    expect(labels(route)).toEqual(['Trabalho', 'PRJ-001']);
    expect(hrefs(route)).toEqual(['/projetos', undefined]);
  });

  it('lista de specs: Trabalho com link e Specs sem link', () => {
    expect(labels({ page: 'specs' })).toEqual(['Trabalho', 'Specs']);
    expect(hrefs({ page: 'specs' })).toEqual(['/projetos', undefined]);
  });

  it('para você: um elo só, sem link', () => {
    expect(labels({ page: 'dashboard' })).toEqual(['Para você']);
    expect(hrefs({ page: 'dashboard' })).toEqual([undefined]);
  });

  it('configurações: um elo só, sem link', () => {
    expect(labels({ page: 'settings' })).toEqual(['Configurações']);
    expect(hrefs({ page: 'settings' })).toEqual([undefined]);
  });

  it('endereço desconhecido: Para você com link e Não encontrada sem link', () => {
    expect(labels({ page: 'missing' })).toEqual(['Para você', 'Não encontrada']);
    expect(hrefs({ page: 'missing' })).toEqual(['/', undefined]);
  });
});

describe('LineageTrail', () => {
  it('a trilha desenhada tem link até o pai e o item atual sem link', () => {
    render(<LineageTrail items={lineageItems(TASK_ROUTE, SPECS)} />);
    expect(screen.getByRole('link', { name: 'SPEC-003' }).getAttribute('href')).toBe('/specs/SPEC-003');
    const current = screen.getByText('TASK-02');
    expect(current.getAttribute('aria-current')).toBe('page');
    expect(current.closest('a')).toBeNull();
  });

  it('cinco níveis: o primeiro e os dois últimos ficam e os do meio vão para o botão Mais níveis', async () => {
    const user = userEvent.setup();
    const items = ['A', 'B', 'C', 'D', 'E'].map((label, index) => ({
      id: label,
      label,
      href: index < 4 ? `/${label}` : undefined,
    }));
    render(<LineageTrail items={items} />);
    expect(screen.getByText('A')).toBeTruthy();
    expect(screen.getByText('D')).toBeTruthy();
    expect(screen.getByText('E')).toBeTruthy();
    expect(screen.queryByText('B')).toBeNull();
    expect(screen.queryByText('C')).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Mais níveis' }));
    expect(screen.getByRole('link', { name: 'B' }).getAttribute('href')).toBe('/B');
    expect(screen.getByRole('link', { name: 'C' }).getAttribute('href')).toBe('/C');
  });

  it('clicar num elo navega sem recarregar', async () => {
    const user = userEvent.setup();
    history.replaceState(null, '', '/');
    render(<LineageTrail items={lineageItems(TASK_ROUTE, SPECS)} />);
    await user.click(screen.getByRole('link', { name: 'SPEC-003' }));
    expect(location.pathname).toBe('/specs/SPEC-003');
  });
});
