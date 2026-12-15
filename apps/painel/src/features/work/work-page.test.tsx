import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { overview, projects } from './work-fixture';
import { WorkPage } from './work-page';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
function mockFetch(handler: (url: string) => Response | Promise<Response>) {
  vi.stubGlobal('fetch', vi.fn((url: string) => Promise.resolve(handler(url))));
}
const serve = () => mockFetch((url) => (url.includes('/api/visao') ? json(overview) : json({ projects })));
const show = (over: Partial<WorkParams> = {}) => render(<WorkPage params={{ ...DEFAULT_WORK_PARAMS, ...over }} version={0} />);
const VIEWS = ['arvore', 'lista', 'quadro'] as const;
const SPEC_COUNT = '1 spec · 3 tarefas';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  history.replaceState(null, '', '/');
});

describe('WorkPage', () => {
  it('abre com o título Trabalho, sem subtítulo e sem botão de nova tarefa', async () => {
    serve();
    for (const view of VIEWS) {
      show({ view });
      expect(await screen.findByRole('heading', { level: 1, name: 'Trabalho' })).toBeTruthy();
      await screen.findByText(SPEC_COUNT);
      expect(screen.queryByText(/Nova tarefa|Opções do quadro|só lê|A hierarquia inteira/)).toBeNull();
      cleanup();
    }
  });

  it('o padrão é Em andamento, nível Specs, com a contagem acima do conteúdo', async () => {
    serve();
    show();
    const summary = await screen.findByText(SPEC_COUNT);
    const table = screen.getByRole('treegrid');
    expect(summary.compareDocumentPosition(table) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('a contagem e os itens são os mesmos nas três vistas', async () => {
    serve();
    for (const view of VIEWS) {
      show({ view });
      expect(await screen.findByText(SPEC_COUNT)).toBeTruthy();
      expect(screen.getAllByText('SPEC-001').length).toBeGreaterThan(0);
      cleanup();
    }
  });

  it('Estado mostra a contagem de cada estado e muda o conjunto', async () => {
    serve();
    show();
    await screen.findByText(SPEC_COUNT);
    const buttons = within(screen.getByRole('group', { name: 'Estado' })).getAllByRole('button');
    expect(buttons.map((button) => button.textContent)).toEqual(['Em andamento (1)', 'Rascunhos (1)', 'Arquivadas (2)', 'Todas (4)']);
    const expected = [['arquivadas', '2 specs · 0 tarefas'], ['todas', '4 specs · 3 tarefas'], ['rascunhos', '1 spec · 0 tarefas']] as const;
    for (const [state, text] of expected) {
      cleanup();
      show({ state });
      expect(await screen.findByText(text)).toBeTruthy();
    }
  });

  it('a busca acha uma spec arquivada a partir de Em andamento', async () => {
    serve();
    show({ view: 'lista' });
    await screen.findByText(SPEC_COUNT);
    fireEvent.change(screen.getByRole('searchbox', { name: 'Buscar por ID ou título' }), { target: { value: 'SPEC-009' } });
    expect(await screen.findByText('1 spec · 0 tarefas')).toBeTruthy();
    expect(screen.getAllByText('SPEC-009').length).toBeGreaterThan(0);
    expect(screen.getByText('Busca em todos os estados')).toBeTruthy();
    expect(location.search).toContain('busca=SPEC-009');
  });

  it('Com pendência deixa só o que espera o usuário', async () => {
    serve();
    show({ pending: true });
    expect(await screen.findByText('1 spec · 1 tarefa')).toBeTruthy();
  });

  it('Nível Tarefas conta e lista as tarefas', async () => {
    serve();
    show({ level: 'tarefas', view: 'lista' });
    await screen.findByText(SPEC_COUNT);
    for (const id of ['TASK-01', 'TASK-02', 'TASK-03']) expect(screen.getAllByText(id).length).toBeGreaterThan(0);
  });

  it('sem item nos filtros mostra Nenhum item com estes filtros e Limpar filtros', async () => {
    serve();
    history.replaceState(null, '', '/trabalho?estado=rascunhos&pendencia=1');
    show({ state: 'rascunhos', pending: true });
    expect(await screen.findByText('Nenhum item com estes filtros')).toBeTruthy();
    expect(screen.queryByRole('table')).toBeNull();
    fireEvent.change(screen.getByRole('searchbox', { name: 'Buscar por ID ou título' }), { target: { value: 'zzz' } });
    fireEvent.click(await screen.findByRole('button', { name: 'Limpar filtros' }));
    await waitFor(() => { expect((screen.getByRole('searchbox') as HTMLInputElement).value).toBe(''); });
    expect(location.pathname).toBe('/trabalho');
  });

  it('mostra o erro quando a API falha', async () => {
    mockFetch(() => json({ error: 'falhou' }, 500));
    show();
    expect(await screen.findByText('Não foi possível ler o harness')).toBeTruthy();
  });

  it('mostra a carga primeiro', () => {
    vi.stubGlobal('fetch', vi.fn(() => new Promise(() => undefined)));
    show();
    expect(screen.getByText('Carregando o trabalho')).toBeTruthy();
  });

  it('sem violação de axe', async () => {
    serve();
    for (const view of VIEWS) {
      const { container } = render(<main><WorkPage params={{ ...DEFAULT_WORK_PARAMS, view }} version={0} /></main>);
      await screen.findByText(SPEC_COUNT);
      const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
      expect(result.violations).toEqual([]);
      cleanup();
    }
  });
});
