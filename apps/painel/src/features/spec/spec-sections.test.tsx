import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { SpecPage } from './spec-page';

const task = (id: string, status: string) => ({ id, title: `Título ${id}`, status, wave: '1', profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '' });
const meta = (status: string, over: object = {}) => ({ id: 'SPEC-001', title: 'Spec', status, type: 'feature', author: 'ana', created_at: '2026-01-02', updated_at: '2026-01-03', refined_at: '', approved_at: '2026-01-04', adjustments: '', ...over });
const autonomy = { desde: 'planned', ate: 'implemented', motivo: 'conduz', data: '2026-12-01T12:00:00Z', regra: 'abc', revogado: '' };
const detail = (status = 'planned', over: object = {}, metaOver: object = {}) => ({
  meta: meta(status, metaOver),
  path: 'vostok/work/specs/approved/SPEC-001.md',
  plan: true,
  markdown: '# Título\n\n## Objetivo\nTexto.\n\n## Requisitos funcionais\nRF-01 texto.\n',
  tasks: [task('TASK-01', 'done'), task('TASK-02', 'pending')],
  autonomy,
  ...over,
});
function open(body: object) {
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response(JSON.stringify(body), { status: 200 }))));
  return render(<SpecPage id="SPEC-001" view="documento" version={0} />);
}
const tabs = () => within(screen.getByRole('tablist', { name: 'Abas da spec' })).getAllByRole('tab');
const selected = () => tabs().find((tab) => tab.getAttribute('aria-selected') === 'true')?.textContent;
const pick = (name: string) => fireEvent.click(screen.getByRole('tab', { name }));
const ready = () => screen.findByRole('tablist', { name: 'Abas da spec' });
const follows = (before: Element, after: Element) => Boolean(before.compareDocumentPosition(after) & Node.DOCUMENT_POSITION_FOLLOWING);

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); window.location.hash = ''; history.replaceState(null, '', '/'); });

describe('SpecPage em abas', () => {
  it('tem o cabeçalho, a faixa e as abas em pílula, sem barra da onda nem seção recolhida', async () => {
    const { container } = open(detail());
    const list = await ready();
    const header = container.querySelector('header') as HTMLElement;
    const band = screen.getByRole('region', { name: 'O essencial' });
    expect(header).toBeTruthy();
    expect(follows(header, band)).toBe(true);
    expect(follows(band, list)).toBe(true);
    for (const tab of tabs()) expect(tab.className).toMatch(/pill/);
    expect(screen.queryByRole('navigation', { name: 'Tarefas da onda' })).toBeNull();
    expect(container.querySelector('details')).toBeNull();
  });

  it('as abas são Tarefas, Documento, Plano, Evidências, Condução e aval e Dados, com Tarefas aberta', async () => {
    open(detail());
    await ready();
    expect(tabs().map((tab) => tab.textContent)).toEqual(['Tarefas2', 'Documento', 'Plano', 'Evidências', 'Condução e aval', 'Dados']);
    expect(selected()).toBe('Tarefas2');
  });

  it('spec sem tarefas abre em Documento', async () => {
    open(detail('planned', { tasks: [] }));
    await ready();
    expect(tabs().map((tab) => tab.textContent)).toEqual(['Tarefas', 'Documento', 'Plano', 'Condução e aval', 'Dados']);
    expect(selected()).toBe('Documento');
    pick('Tarefas');
    expect(screen.getByText('Sem tarefas. Criadas na aprovação do plano.')).toBeTruthy();
  });

  it('com evidência a conferir aparece a aba Evidências', async () => {
    open(detail('planned', { tasks: [task('TASK-01', 'done'), { ...task('TASK-02', 'in_progress'), pending_reviews: 2 }] }));
    await ready();
    expect(tabs().map((tab) => tab.textContent)).toEqual(['Tarefas2', 'Documento', 'Plano', 'Evidências2', 'Condução e aval', 'Dados']);
    pick('Evidências (2)');
    const list = screen.getByRole('list', { name: 'Evidências por tarefa' });
    expect(list.textContent).toContain('2 a conferir');
  });

  it('não tem Voltar', async () => {
    open(detail());
    await ready();
    expect(screen.queryByRole('link', { name: /Voltar|Specs/ })).toBeNull();
  });

  it('o cabeçalho traz o tipo, o ID, o selo e a descrição', async () => {
    const { container } = open(detail());
    await ready();
    const header = within(container.querySelector('header') as HTMLElement);
    expect(header.getByText('Spec', { selector: 'span' })).toBeTruthy();
    for (const text of ['SPEC-001', 'planejada', 'Texto.']) expect(header.getByText(text)).toBeTruthy();
  });

  it('a faixa mostra estado, próximo passo e a pendência', async () => {
    open(detail());
    await ready();
    const band = screen.getByRole('region', { name: 'O essencial' });
    for (const text of ['1 de 2', 'tarefas', 'TASK-02 · pendente (onda 1)', 'aval até implemented', '1 aprovação']) expect(band.textContent).toContain(text);
  });

  it('a spec com tarefa bloqueada mostra o motivo inteiro e Abrir TASK-NN, com Conferir ao lado quando há evidências', async () => {
    const reason = 'aguarda a revisão do contrato de pagamentos, que o time ainda não respondeu ao pedido feito na semana passada';
    open(detail('planned', { tasks: [{ ...task('TASK-01', 'blocked'), waiting_reason: reason }, { ...task('TASK-02', 'awaiting_review'), pending_reviews: 2 }] }));
    await ready();
    const band = within(screen.getByRole('region', { name: 'O essencial' }));
    expect(band.getByText(reason)).toBeTruthy();
    expect(band.getAllByRole('button').map((button) => button.textContent)).toEqual(['Abrir TASK-01', 'Conferir 2 evidências']);
    expect(band.getByRole('button', { name: 'Abrir TASK-01' }).className).toMatch(/danger/);
    expect(band.getByRole('button', { name: 'Conferir 2 evidências' }).className).toMatch(/primary/);
    fireEvent.click(band.getByRole('button', { name: 'Abrir TASK-01' }));
    expect(window.location.pathname).toBe('/tarefas/SPEC-001/TASK-01');
  });

  it('a spec bloqueada sem evidências a conferir tem só o Abrir, em vermelho', async () => {
    open(detail('planned', { tasks: [{ ...task('TASK-01', 'blocked'), waiting_reason: 'aguarda o contrato' }, task('TASK-02', 'pending')] }));
    await ready();
    const band = within(screen.getByRole('region', { name: 'O essencial' }));
    expect(band.getAllByRole('button').map((button) => button.textContent)).toEqual(['Abrir TASK-01']);
    expect(band.getByRole('button', { name: 'Abrir TASK-01' }).className).toMatch(/danger/);
    expect(band.getByText('aguarda o contrato')).toBeTruthy();
  });

  it('o aviso de plano desatualizado fica entre o cabeçalho e a faixa', async () => {
    const { container } = open(detail('planned', { plan_outdated: true }));
    await ready();
    const notice = container.querySelector('aside') as HTMLElement;
    expect(notice.textContent).toContain('Plano desatualizado');
    expect(follows(container.querySelector('header') as HTMLElement, notice)).toBe(true);
    expect(follows(notice, screen.getByRole('region', { name: 'O essencial' }))).toBe(true);
    pick('Documento');
    expect(screen.getAllByText('Plano desatualizado').length).toBe(1);
  });

  it('spec sem a seção Objetivo mostra o cabeçalho sem resumo', async () => {
    const { container } = open(detail('draft', { markdown: '# Título\n\nTexto solto do rascunho.\n', tasks: [], plan: false }));
    await ready();
    const header = container.querySelector('header') as HTMLElement;
    expect(header.textContent).not.toContain('Texto solto do rascunho.');
    expect(header.querySelector('p')).toBeNull();
  });

  it('as tarefas mostram tipo, título, ID, selo e o link do quadro', async () => {
    open(detail());
    await ready();
    expect(selected()).toBe('Tarefas2');
    const table = screen.getByRole('table', { name: 'Tarefas da spec' });
    for (const text of ['Tarefa', 'Título TASK-02', 'TASK-02', 'pendente']) expect(table.textContent).toContain(text);
    expect(screen.getByRole('link', { name: 'Ver no quadro' }).getAttribute('href')).toBe('/tarefas?spec=SPEC-001');
  });

  it('o link Ver no quadro fica depois da tabela das tarefas', async () => {
    open(detail());
    await ready();
    const table = screen.getByRole('table', { name: 'Tarefas da spec' });
    const link = screen.getByRole('link', { name: 'Ver no quadro' });
    expect(follows(table, link)).toBe(true);
  });

  it('o documento continua com as partes em abas', async () => {
    open(detail());
    await ready();
    expect(screen.queryByRole('tablist', { name: 'Partes da spec' })).toBeNull();
    pick('Documento');
    const panel = screen.getAllByRole('tabpanel').find((item) => !item.hidden && item.getAttribute('aria-labelledby') === screen.getByRole('tab', { name: 'Documento' }).id) as HTMLElement;
    const parts = within(panel).getByRole('tablist', { name: 'Partes da spec' });
    expect(within(parts).getAllByRole('tab').map((tab) => tab.textContent)).toEqual(['Visão geral', 'Requisitos']);
  });

  it('spec filha mostra o projeto com link e a onda', async () => {
    open(detail('planned', {}, { parent: 'PRJ-001', project_wave: '2' }));
    const link = await screen.findByRole('link', { name: 'PRJ-001' });
    expect(link.getAttribute('href')).toBe('/projetos/PRJ-001');
    expect(link.parentElement?.textContent).toBe('Projeto PRJ-001 · Onda 2');
  });

  it('spec filha sem onda mostra só o projeto', async () => {
    const { container } = open(detail('planned', {}, { parent: 'PRJ-001' }));
    const link = await screen.findByRole('link', { name: 'PRJ-001' });
    expect(link.parentElement?.textContent).toBe('Projeto PRJ-001');
    expect(container.querySelector('header')?.textContent).not.toMatch(/Onda/);
  });

  it('spec avulsa não mostra projeto nem onda', async () => {
    const { container } = open(detail());
    await ready();
    expect(container.querySelector('a[href^="/projetos/"]')).toBeNull();
    expect(container.querySelector('header')?.textContent).not.toMatch(/Onda/);
  });

  it('a âncora #requisitos abre a aba Documento e a parte Requisitos', async () => {
    window.location.hash = '#requisitos';
    open(detail());
    await ready();
    expect(selected()).toBe('Documento');
    const parts = screen.getByRole('tablist', { name: 'Partes da spec' });
    expect(within(parts).getByRole('tab', { name: 'Requisitos' }).getAttribute('aria-selected')).toBe('true');
  });

  it('o cancelamento fica no fim da aba Dados da spec que ainda pode ser cancelada', async () => {
    open(detail('draft'));
    await ready();
    pick('Dados');
    const cancel = screen.getByRole('button', { name: 'Cancelar a spec' });
    expect(follows(screen.getByText('vostok/work/specs/approved/SPEC-001.md'), cancel)).toBe(true);
    cleanup();
    open(detail('implemented'));
    await ready();
    pick('Dados');
    expect(screen.getByText('vostok/work/specs/approved/SPEC-001.md')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Cancelar a spec' })).toBeNull();
  });

  it('o parâmetro aba abre a aba da spec', async () => {
    history.replaceState(null, '', '/specs/SPEC-001?aba=dados');
    open(detail());
    await ready();
    expect(selected()).toBe('Dados');
    pick('Documento');
    expect(window.location.search).toBe('?aba=documento');
    pick('Tarefas (2)');
    expect(window.location.search).toBe('');
    cleanup();
    history.replaceState(null, '', '/');
    window.location.hash = '#aval';
    open(detail());
    await ready();
    expect(selected()).toBe('Condução e aval');
  });

  it('as abas Tarefas e Evidências mostram a contagem', async () => {
    open(detail('planned', { tasks: [{ ...task('TASK-01', 'done'), pending_reviews: 2 }, task('TASK-02', 'pending')] }));
    await ready();
    expect(screen.getByRole('tab', { name: 'Tarefas (2)' }).textContent).toBe('Tarefas2');
    expect(screen.getByRole('tab', { name: 'Evidências (2)' }).textContent).toBe('Evidências2');
    expect(screen.getByRole('tab', { name: 'Documento' }).textContent).toBe('Documento');
  });

  it('o Documento tem as partes em pílulas de 32 px', async () => {
    open(detail());
    await ready();
    pick('Documento');
    const parts = screen.getByRole('tablist', { name: 'Partes da spec' });
    for (const tab of within(parts).getAllByRole('tab')) expect(tab.className).toMatch(/pill/);
    expect((parts.parentElement as HTMLElement).className).toMatch(/subtabs/);
  });
});
