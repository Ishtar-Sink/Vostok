import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ProjectPage } from './project-page';

const detail = (over: object = {}) => ({
  meta: { id: 'PRJ-001', title: 'Loja', status: 'clear', created_at: '2026-12-05T19:00:00Z', research: 'informados', research_reason: '' },
  path: 'vostok/work/projects/PRJ-001',
  archived: false,
  brief: '# PRJ-001: Loja\n\n## Objetivo\n\nVender pela internet.',
  children: [
    { id: 'SPEC-101', title: 'Catálogo', status: 'implemented', tasks_done: 1, tasks_total: 2 },
    { id: 'SPEC-102', title: 'Carrinho', status: 'draft', tasks_done: 0, tasks_total: 0 },
  ],
  by_status: [{ status: 'draft', count: 1 }, { status: 'refined', count: 1 }],
  tasks_done: 1,
  tasks_total: 2,
  waves: [{ wave: 1, specs: [{ proposed: 'P-01', title: 'Catálogo', spec: 'SPEC-101', status: 'refined' }] }],
  pendencies: ['PRJ-001: Definir o meio de pagamento'],
  loops: [],
  autonomy: { desde: 'clear', ate: 'implemented', motivo: 'conduzir a loja', data: '2026-12-05T20:00:00Z', correlation_hash: 'abc', children_hash: 'def', revogado: '' },
  cancelled: [],
  ...over,
});
function open(over: object = {}) {
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response(JSON.stringify(detail(over)), { status: 200 }))));
  return render(<ProjectPage id="PRJ-001" version={0} />);
}
const tabs = () => within(screen.getByRole('tablist', { name: 'Abas do projeto' })).getAllByRole('tab');
const selected = () => tabs().find((tab) => tab.getAttribute('aria-selected') === 'true')?.textContent;
const pick = (name: string) => fireEvent.click(screen.getByRole('tab', { name }));
const ready = () => screen.findByRole('heading', { level: 1, name: 'Loja' });
const follows = (before: Element, after: Element) => Boolean(before.compareDocumentPosition(after) & Node.DOCUMENT_POSITION_FOLLOWING);
afterEach(() => { cleanup(); vi.unstubAllGlobals(); window.location.hash = ''; history.replaceState(null, '', '/'); });

describe('ProjectPage em abas', () => {
  it('tem o cabeçalho, a faixa e as abas em pílula, sem barra da onda nem seção recolhida', async () => {
    const { container } = open();
    await ready();
    const header = container.querySelector('header') as HTMLElement;
    const band = screen.getByRole('region', { name: 'O essencial' });
    const list = screen.getByRole('tablist', { name: 'Abas do projeto' });
    expect(header).toBeTruthy();
    expect(follows(header, band)).toBe(true);
    expect(follows(band, list)).toBe(true);
    for (const tab of tabs()) expect(tab.className).toMatch(/pill/);
    expect(screen.queryByRole('navigation', { name: 'Tarefas da onda' })).toBeNull();
    expect(container.querySelector('details')).toBeNull();
  });

  it('as abas são Specs, Documento, Pendências, Condução e aval e Dados, com Specs aberta', async () => {
    open();
    await ready();
    expect(tabs().map((tab) => tab.textContent)).toEqual(['Specs2', 'Documento', 'Pendências1', 'Condução e aval', 'Dados']);
    expect(selected()).toBe('Specs2');
  });

  it('não tem Voltar', async () => {
    open();
    await ready();
    expect(screen.queryByRole('link', { name: /Voltar|Projetos/ })).toBeNull();
  });

  it('o cabeçalho traz o tipo, o ID, o selo e a descrição', async () => {
    const { container } = open();
    await ready();
    const header = within(container.querySelector('header') as HTMLElement);
    expect(header.getByText('Projeto')).toBeTruthy();
    expect(header.getByText('PRJ-001')).toBeTruthy();
    expect(header.getByText('em andamento')).toBeTruthy();
    expect(header.getByText('Vender pela internet.')).toBeTruthy();
  });

  it('a faixa mostra estado, próximo passo e as pendências', async () => {
    open();
    await ready();
    const band = screen.getByRole('region', { name: 'O essencial' });
    for (const text of ['Estado', '1 de 2', 'specs concluídas', 'Parado', '1 pendência aberta']) expect(band.textContent).toContain(text);
    fireEvent.click(within(band).getByRole('button', { name: 'Ver 1 pendência' }));
    expect(selected()).toBe('Pendências1');
    expect(screen.getByText('PRJ-001: Definir o meio de pagamento')).toBeTruthy();
  });

  it('os filhos mostram tipo, título, ID, progresso, selo e anel', async () => {
    open();
    await ready();
    expect(selected()).toBe('Specs2');
    const list = screen.getByRole('list', { name: 'Specs da onda 1' });
    const link = within(list).getAllByRole('link')[0];
    expect(link.getAttribute('href')).toBe('/specs/SPEC-101');
    for (const text of ['Spec', 'Catálogo', 'SPEC-101 · 1 de 2', 'implementada']) expect(link.textContent).toContain(text);
    expect(within(link).getByTitle('1 de 2 concluídas')).toBeTruthy();
  });

  it('as canceladas aparecem na aba Specs, abaixo das filhas', async () => {
    open({ cancelled: [{ id: 'SPEC-104', title: 'Cupons', reason: 'x' }] });
    await ready();
    expect(selected()).toBe('Specs3');
    const children = screen.getByRole('list', { name: 'Specs da onda 1' });
    const cancelled = screen.getByRole('list', { name: 'Canceladas' });
    expect(within(cancelled).getByRole('link', { name: /SPEC-104/ })).toBeTruthy();
    expect(follows(children, cancelled)).toBe(true);
  });

  it('sem canceladas a lista Canceladas não aparece', async () => {
    open();
    await ready();
    expect(screen.getByRole('list', { name: 'Specs da onda 1' })).toBeTruthy();
    expect(screen.queryByRole('list', { name: 'Canceladas' })).toBeNull();
    expect(screen.queryByRole('heading', { name: 'Canceladas' })).toBeNull();
  });

  it('sem filhas nem canceladas a primeira aba é Documento', async () => {
    open({ children: [] });
    await ready();
    expect(tabs().map((tab) => tab.textContent)).toEqual(['Documento', 'Pendências1', 'Condução e aval', 'Dados']);
    expect(selected()).toBe('Documento');
  });

  it('a âncora #pendencias abre a aba Pendências', async () => {
    window.location.hash = '#pendencias';
    open();
    await ready();
    expect(selected()).toBe('Pendências1');
  });

  it('a âncora antiga #brief abre a aba Documento', async () => {
    window.location.hash = '#brief';
    open();
    await ready();
    expect(selected()).toBe('Documento');
    pick('Dados');
    expect(selected()).toBe('Dados');
  });

  it('o parâmetro aba abre a aba do projeto', async () => {
    history.replaceState(null, '', '/projetos/PRJ-001?aba=pendencias');
    open();
    await ready();
    expect(selected()).toBe('Pendências1');
    pick('Dados');
    expect(window.location.search).toBe('?aba=dados');
    pick('Specs (2)');
    expect(window.location.search).toBe('');
    cleanup();
    history.replaceState(null, '', '/');
    window.location.hash = '#aval';
    open();
    await ready();
    expect(selected()).toBe('Condução e aval');
  });

  it('as abas Specs e Pendências mostram a contagem', async () => {
    open();
    await ready();
    expect(screen.getByRole('tab', { name: 'Specs (2)' }).textContent).toBe('Specs2');
    expect(screen.getByRole('tab', { name: 'Pendências (1)' }).textContent).toBe('Pendências1');
    expect(screen.getByRole('tab', { name: 'Documento' }).textContent).toBe('Documento');
    cleanup();
    open({ cancelled: [{ id: 'SPEC-103', title: 'Frete', reason: 'fora' }] });
    await ready();
    expect(screen.getByRole('tab', { name: 'Specs (3)' }).textContent).toBe('Specs3');
  });
});
