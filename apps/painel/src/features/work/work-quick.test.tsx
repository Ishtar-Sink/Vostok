import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { OverviewWithQuick } from '../../shared/api-quick';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { overview, projects } from './work-fixture';
import { WorkPage } from './work-page';
import { avulsas } from './work-quick-fixture';

const GROUP = 'Tarefas avulsas';
const VIEWS = ['arvore', 'lista', 'quadro'] as const;
const json = (body: unknown) => new Response(JSON.stringify(body), { status: 200 });

function serve(over: Partial<OverviewWithQuick> = { avulsas }) {
  const body = { ...overview, ...over };
  vi.stubGlobal('fetch', vi.fn((url: string) => Promise.resolve(url.includes('/api/visao') ? json(body) : json({ projects }))));
}

async function show(over: Partial<WorkParams> = {}) {
  render(<WorkPage params={{ ...DEFAULT_WORK_PARAMS, ...over }} version={0} />);
  await screen.findByRole('heading', { level: 1, name: 'Trabalho' });
}

const shownIds = () => avulsas.map((quick) => quick.id).filter((id) => screen.queryAllByText(id).length > 0);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  history.replaceState(null, '', '/');
});

describe('Tarefas avulsas no Trabalho', () => {
  it('mostra o grupo Tarefas avulsas na Árvore', async () => {
    serve();
    await show();
    expect(screen.getByText(GROUP)).toBeTruthy();
    expect(screen.getByText('2 tarefas')).toBeTruthy();
    expect(shownIds()).toEqual(['QT-001', 'QT-004']);
    expect(screen.getByRole('link', { name: 'Abrir QT-001' }).getAttribute('href')).toBe('/tarefas/QT-001');
  });

  it('mostra a seção das avulsas na Lista', async () => {
    serve();
    await show({ view: 'lista' });
    expect(within(screen.getByRole('table', { name: GROUP })).getByText('QT-001')).toBeTruthy();
  });

  it('mostra a seção das avulsas no Quadro com as colunas de tarefa', async () => {
    serve();
    await show({ view: 'quadro' });
    const region = within(screen.getByRole('region', { name: GROUP }));
    expect(within(region.getByRole('list', { name: 'Em execução' })).getByText('QT-001')).toBeTruthy();
    expect(within(region.getByRole('list', { name: 'Aguardando aprovação' })).getByText('QT-004')).toBeTruthy();
  });

  it('aplica o filtro de estado às avulsas', async () => {
    serve();
    const expected = [
      ['andamento', ['QT-001', 'QT-004']],
      ['arquivadas', ['QT-003']],
      ['todas', ['QT-001', 'QT-002', 'QT-003', 'QT-004']],
      ['rascunhos', []],
    ] as const;
    for (const [state, ids] of expected) {
      await show({ state, view: 'lista' });
      expect(shownIds()).toEqual(ids);
      expect(screen.queryAllByRole('region', { name: GROUP })).toHaveLength(ids.length > 0 ? 1 : 0);
      cleanup();
    }
  });

  it('aplica a busca e a pendência às avulsas', async () => {
    serve();
    await show({ search: 'QT-002', view: 'lista' });
    expect(shownIds()).toEqual(['QT-002']);
    cleanup();
    await show({ pending: true, view: 'lista' });
    expect(shownIds()).toEqual(['QT-004']);
  });

  it('mostra a promovida com o status e a coluna Promovidas em Todas', async () => {
    serve();
    await show({ state: 'todas', view: 'quadro' });
    expect(within(screen.getByRole('list', { name: 'Promovidas' })).getByText('QT-002')).toBeTruthy();
    cleanup();
    await show({ state: 'todas', view: 'lista' });
    expect(within(screen.getByRole('table', { name: GROUP })).getByText('promovida')).toBeTruthy();
  });

  it('só mostra o grupo quando há avulsa', async () => {
    for (const view of VIEWS) {
      serve();
      await show({ view });
      expect(screen.getAllByText(GROUP).length).toBeGreaterThan(0);
      cleanup();
      for (const none of [{ avulsas: [] }, {}]) {
        serve(none);
        await show({ view });
        expect(screen.getAllByText('SPEC-001').length).toBeGreaterThan(0);
        expect(screen.queryByText(GROUP)).toBeNull();
        cleanup();
      }
    }
  });

  it('mostra as avulsas num projeto sem spec', async () => {
    serve({ avulsas, specs: [], archived: [] });
    for (const view of VIEWS) {
      await show({ view });
      expect(screen.getAllByText(GROUP).length).toBeGreaterThan(0);
      expect(screen.queryByText('Nenhum item com estes filtros')).toBeNull();
      cleanup();
    }
  });
});
