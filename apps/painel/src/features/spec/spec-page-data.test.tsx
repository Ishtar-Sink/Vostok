import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { SpecPage } from './spec-page';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function showModal() { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close() { this.removeAttribute('open'); };
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); history.replaceState(null, '', '/'); });

const pick = async (name: string) => fireEvent.click(await screen.findByRole('tab', { name }));
const counts = (a: number, n: number, r: number, c: number) => ({ a_conferir: a, nao_geradas: n, recusadas: r, conferidas: c });
const task = (id: string, status: string, evidence_counts = counts(0, 0, 0, 0)) => ({ id, title: `Título ${id}`, status, wave: '1', profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', evidence_counts });
const spec = (over: object = {}, status = 'planned') => ({
  meta: { id: 'SPEC-001', title: 'Spec de exemplo', status, type: 'feature', author: 'ana', created_at: '2026-12-01T10:00:00Z', updated_at: '2026-12-04T10:00:00Z', refined_at: '2026-12-02T10:00:00Z', approved_at: '2026-12-03T10:00:00Z', adjustments: '2', parent: 'PRJ-001', project_wave: '2' },
  path: 'vostok/work/specs/approved/SPEC-001.md',
  plan: true,
  plan_outdated: false,
  markdown: '# T\n\n## Objetivo\nResumo da spec.\n\n## Escopo\nMais.\n',
  tasks: [task('TASK-01', 'awaiting_review', counts(2, 1, 0, 3)), task('TASK-02', 'done', counts(0, 0, 1, 4))],
  autonomy: { desde: 'approved', ate: 'implemented', motivo: 'conduzir a spec', data: '2026-12-03T11:00:00Z', regra: '', revogado: '' },
  decisions: [{ number: '1', date: '2026-12-03T12:00:00Z', stage: 'plan-tasks', decision: 'Seguir o plano', checks: 'C1', source: 'SPEC-001' }],
  loops: [{ number: 1, date: '2026-12-05T20:00:00Z', signal: 'validacao-recusada', target: 'SPEC-001', task: null, signature: '3f2a9c1b7d4e', count: 3, limit: 2, brake: true }],
  ...over,
});
function open(over: object = {}, status = 'planned') {
  vi.stubGlobal('fetch', vi.fn((url: string) => Promise.resolve(url.startsWith('/api/planos') ? json({ id: 'SPEC-001', path: 'p.md', markdown: '## Plano\nx' }) : json(spec(over, status)))));
  return render(<SpecPage id="SPEC-001" view="documento" version={0} />);
}

describe('dados da página da spec', () => {
  it('a aba Plano abre pelo clique e mostra o plano', async () => {
    open();
    await pick('Plano');
    expect(await screen.findByText('Revisão')).toBeTruthy();
  });

  it('sem plano não há aba Plano', async () => {
    open({ plan: false });
    await screen.findByRole('tab', { name: /Tarefas/ });
    expect(screen.queryByRole('tab', { name: 'Plano' })).toBeNull();
  });

  it('a aba Evidências mostra a contagem por estado de cada tarefa', async () => {
    open();
    await pick('Evidências (2)');
    const list = await screen.findByRole('list', { name: 'Evidências por tarefa' });
    const first = within(list).getByRole('link', { name: /TASK-01/ });
    expect(first.getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-01?aba=evidencias');
    expect(first.textContent).toContain('2 a conferir · 1 não gerada · 0 recusadas · 3 conferidas');
    expect(within(list).getByRole('link', { name: /TASK-02/ }).textContent).toContain('0 a conferir · 0 não geradas · 1 recusada · 4 conferidas');
    expect(within(list).getByRole('link', { name: /TASK-02/ }).getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-02?aba=evidencias');
  });

  it('o resumo cita as bloqueadas quando há', async () => {
    const summary = async (bloqueadas: number) => {
      open({ tasks: [task('TASK-01', 'awaiting_review', { ...counts(1, 0, 0, 2), bloqueadas } as never)] });
      await pick('Evidências (1)');
      const list = await screen.findByRole('list', { name: 'Evidências por tarefa' });
      const text = within(list).getByRole('link', { name: /TASK-01/ }).textContent;
      cleanup();
      return text;
    };
    expect(await summary(1)).toContain('1 a conferir · 1 bloqueada · 0 não geradas');
    expect(await summary(2)).toContain('· 2 bloqueadas ·');
    expect(await summary(0)).toContain('1 a conferir · 0 não geradas');
  });

  it('a aba Evidências aparece mesmo sem nada a conferir', async () => {
    open({ tasks: [task('TASK-01', 'done', counts(0, 0, 0, 2))] });
    await pick('Evidências');
    const list = await screen.findByRole('list', { name: 'Evidências por tarefa' });
    expect(within(list).getByRole('link', { name: /TASK-01/ }).textContent).toContain('0 a conferir · 0 não geradas · 0 recusadas · 2 conferidas');
  });

  it('o cabeçalho e a aba Dados trazem projeto, onda e as datas', async () => {
    open();
    const line = (await screen.findByRole('link', { name: 'PRJ-001' })).parentElement as HTMLElement;
    expect(line.textContent).toBe('Projeto PRJ-001 · Onda 2');
    await pick('Dados');
    for (const term of ['Status', 'Tipo', 'Autor', 'Criada', 'Refinada', 'Aprovada', 'Atualizada', 'Ajustes', 'Projeto', 'Onda']) {
      expect(screen.getByText(term, { selector: 'dt' })).toBeTruthy();
    }
    expect(screen.getByText('vostok/work/specs/approved/SPEC-001.md')).toBeTruthy();
    cleanup();
    open({ meta: { ...spec().meta, status: 'cancelled', cancelled_at: '2026-12-06T10:00:00Z', cancel_reason: 'mudou o escopo' } }, 'cancelled');
    await pick('Dados');
    expect(screen.getByText('Cancelada', { selector: 'dt' })).toBeTruthy();
    expect(screen.getByText('Motivo', { selector: 'dt' })).toBeTruthy();
    expect(screen.getByText('mudou o escopo')).toBeTruthy();
  });

  it('a aba Condução e aval traz o aval, as decisões e as voltas', async () => {
    open();
    await pick('Condução e aval');
    for (const text of ['Condução autônoma', 'Desde', 'Até', 'conduzir a spec', 'Aval dado em', 'Seguir o plano', 'Voltas detectadas']) {
      expect(screen.getAllByText(text).length).toBeGreaterThan(0);
    }
  });

  it('Cancelar a spec fica no fim da aba Dados e exige o motivo', async () => {
    open();
    await pick('Dados');
    const path = screen.getByText('vostok/work/specs/approved/SPEC-001.md');
    const heading = screen.getByRole('heading', { name: 'Cancelar a spec' });
    expect(path.compareDocumentPosition(heading) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Cancelar a spec' }));
    const dialog = await screen.findByRole('dialog', { name: 'Cancelar a SPEC-001' });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Confirmar o cancelamento' }));
    expect(await screen.findByText('Escreva o motivo.')).toBeTruthy();
    cleanup();
    open({}, 'implemented');
    await pick('Dados');
    expect(screen.queryByRole('button', { name: 'Cancelar a spec' })).toBeNull();
  });
});
