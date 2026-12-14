import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { OpenSpec, TaskSummary } from '../shared/api';
import { ActiveList } from './active-list';

afterEach(cleanup);
beforeEach(() => {
  history.replaceState(null, '', '/');
});

function task(id: string, status: string, type = 'tarefa'): TaskSummary {
  return { id, title: `Título ${id}`, status, type } as TaskSummary;
}

function spec(id: string, parent: string | undefined, tasks: TaskSummary[], status = 'planned'): OpenSpec {
  return { meta: { id, title: `Título ${id}`, parent, status } as OpenSpec['meta'], plan: false, plan_outdated: false, tasks };
}

const reviewTask = { ...task('TASK-01', 'awaiting_review'), pending_reviews: 1 };
const ACTIVE = [
  spec('SPEC-021', undefined, [], 'refined'),
  spec('SPEC-022', undefined, [reviewTask]),
  spec('SPEC-023', undefined, [task('TASK-01', 'blocked')]),
  spec('SPEC-030', undefined, [], 'draft'),
  spec('SPEC-031', undefined, [task('TASK-01', 'done')], 'implemented'),
];
const MANY = [...ACTIVE, ...[24, 25, 26, 27, 28, 29].map((n) => spec(`SPEC-0${String(n)}`, undefined, [task('TASK-01', 'in_progress')]))];
const activeLinks = () => within(screen.getByRole('navigation', { name: 'Em andamento' })).getAllByRole('link');

describe('ActiveList', () => {
  it('mostra Em andamento com as specs por urgência, sem rascunho nem concluída', () => {
    render(<ActiveList specs={ACTIVE} />);
    expect(screen.getByText('Em andamento')).toBeTruthy();
    const links = activeLinks();
    expect(links.map((link) => link.getAttribute('href'))).toEqual(['/specs/SPEC-023', '/specs/SPEC-022', '/specs/SPEC-021']);
    expect(links.map((link) => link.textContent)).toEqual([
      expect.stringMatching(/SPEC-023.*1 bloqueada.*Título SPEC-023/),
      expect.stringMatching(/SPEC-022.*1 a conferir.*Título SPEC-022/),
      expect.stringMatching(/SPEC-021.*1 aprovação.*Título SPEC-021/),
    ]);
    expect(screen.queryByRole('tree')).toBeNull();
    expect(screen.queryByText(/SPEC-030|SPEC-031/)).toBeNull();
    expect(screen.queryByRole('link', { name: /Ver todas/ })).toBeNull();
  });

  it('com 9 specs ativas mostra 5 linhas e Ver todas (9), que leva ao Trabalho em Em andamento', () => {
    render(<ActiveList specs={MANY} />);
    const links = activeLinks();
    const more = screen.getByRole('link', { name: 'Ver todas (9)' });
    const rows = links.filter((link) => link !== more);
    expect(rows).toHaveLength(5);
    expect(rows.slice(0, 3).map((link) => link.getAttribute('href'))).toEqual(['/specs/SPEC-023', '/specs/SPEC-022', '/specs/SPEC-021']);
    expect(rows[3].textContent).toMatch(/1 em execução/);
    expect(more.getAttribute('href')).toBe('/trabalho');
    expect(screen.queryByText(/SPEC-030|SPEC-031/)).toBeNull();
  });

  it('com 5 specs ativas mostra as 5, sem Ver todas', () => {
    render(<ActiveList specs={MANY.slice(0, 7)} />);
    expect(activeLinks()).toHaveLength(5);
    expect(screen.queryByRole('link', { name: /Ver todas/ })).toBeNull();
  });

  it('sem spec em andamento mostra o texto vazio', () => {
    render(<ActiveList specs={[spec('SPEC-030', undefined, [], 'draft')]} />);
    expect(screen.getByText('Nenhuma spec em andamento.')).toBeTruthy();
    expect(screen.queryByRole('link')).toBeNull();
  });

  it('a spec da página fica marcada', () => {
    render(<ActiveList specs={ACTIVE} current="SPEC-022" />);
    const links = activeLinks();
    const current = links.find((link) => link.getAttribute('href') === '/specs/SPEC-022');
    expect(current?.getAttribute('aria-current')).toBe('true');
    const others = links.filter((link) => link !== current);
    expect(others).toHaveLength(2);
    for (const link of others) expect(link.hasAttribute('aria-current')).toBe(false);
  });

  it('a spec marcada que passa das 5 mais urgentes não entra na lista', () => {
    render(<ActiveList specs={MANY} current="SPEC-024" />);
    for (const link of activeLinks()) expect(link.hasAttribute('aria-current')).toBe(false);
    expect(screen.queryByText('SPEC-024')).toBeNull();
  });

  it('sem título quando heading é falso', () => {
    render(<ActiveList specs={ACTIVE} heading={false} />);
    expect(screen.queryByText('Em andamento')).toBeNull();
    expect(screen.getByRole('navigation', { name: 'Em andamento' })).toBeTruthy();
  });

  it('clicar numa spec cria uma entrada só no histórico', async () => {
    const user = userEvent.setup();
    render(<ActiveList specs={ACTIVE} />);
    const link = screen.getByRole('link', { name: /SPEC-023/ });
    const before = history.length;
    await user.click(link);
    expect(history.length).toBe(before + 1);
    expect(location.pathname).toBe(link.getAttribute('href'));
  });
});
