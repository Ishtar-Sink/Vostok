import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { TaskPage } from './task-page';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
const state = (over: object = {}) => ({ id: 'TASK-02', title: 'Criar a tela', description: 'Descrição', status: 'in_progress', wave: '1', profile: 'padrao', persona: 'dev', model: 'm', depends_on: 'TASK-01', covers: 'RF-01', approved_at: '', attempts: '0', tests_result: '', regression_result: '', evidence_result: '', ...over });
const taskDetail = (over: object = {}) => ({
  spec: 'SPEC-001',
  state: state(over),
  files: { executivo: '## Resumo\nTexto executivo.', tecnico: '## T\nTexto técnico.', criterios: '## C\n- [ ] item', execucao: '## E\nPassos.', verificacao: '## V\nComandos.', registro: '## R\nLinhas.' },
  evidence: [],
  manual_evidence: [],
});
const summary = (id: string) => ({ id, title: id, status: 'done', wave: '1', profile: 'padrao', covers: '' });
const specDetail = { meta: { id: 'SPEC-001', title: 'Spec', status: 'planned' }, path: 'p', plan: true, markdown: '# S\n', tasks: [summary('TASK-01'), summary('TASK-02'), summary('TASK-03')] };
const toReview = [{ name: 'a.txt', kind: 'automática', status: 'a conferir', reason: '' }];
const loop = { number: 1, date: '2026-12-01T10:00:00Z', signal: 'ajustes-tarefa', target: 'TASK-02', task: 'TASK-02', signature: '3f2a9c1b7d4e', count: 5, limit: 4, brake: false };

function mockRoutes(details: Record<string, unknown> = {}) {
  vi.stubGlobal('fetch', vi.fn((url: string) => {
    if (url.endsWith('/mudancas')) return Promise.resolve(json({ base: 'abc', frozen: false, reason: null, added: 0, removed: 0, files: [] }));
    if (!url.startsWith('/api/tarefas')) return Promise.resolve(json(specDetail));
    const id = url.split('/').pop() as string;
    return Promise.resolve(json(details[id] ?? taskDetail({ id })));
  }));
}
const tabs = () => within(screen.getByRole('tablist', { name: 'Abas da tarefa' })).getAllByRole('tab');
const selected = () => tabs().find((tab) => tab.getAttribute('aria-selected') === 'true')?.textContent;
const pick = (name: string) => fireEvent.click(screen.getByRole('tab', { name }));
const panel = () => screen.getAllByRole('tabpanel')[0];
const follows = (before: Element, after: Element) => Boolean(before.compareDocumentPosition(after) & Node.DOCUMENT_POSITION_FOLLOWING);
const ready = () => screen.findByRole('heading', { level: 1, name: 'Criar a tela' });

beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function showModal() { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close() { this.removeAttribute('open'); };
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  window.scrollTo = vi.fn();
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); window.location.hash = ''; history.replaceState(null, '', '/'); });

describe('TaskPage em abas', () => {
  it('tem o cabeçalho, a faixa, a barra da onda e as abas em pílula, sem seção recolhida', async () => {
    mockRoutes({ 'TASK-02': { ...taskDetail(), loops: [loop] } });
    const { container } = render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    const header = container.querySelector('header') as HTMLElement;
    const band = screen.getByRole('region', { name: 'O essencial' });
    const wave = await screen.findByRole('navigation', { name: 'Tarefas da onda' });
    const list = screen.getByRole('tablist', { name: 'Abas da tarefa' });
    expect(header).toBeTruthy();
    expect(follows(header, band)).toBe(true);
    expect(follows(band, wave)).toBe(true);
    expect(follows(wave, list)).toBe(true);
    for (const tab of tabs()) expect(tab.className).toMatch(/pill/);
    expect(container.querySelector('details')).toBeNull();
  });

  it('as abas são Resumo, Evidências, Mudanças, Para o agente, Condução e aval e Dados, com Resumo aberta', async () => {
    mockRoutes();
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(tabs().map((tab) => tab.textContent)).toEqual(['Resumo1', 'Evidências', 'Mudanças', 'Para o agente', 'Condução e aval', 'Dados']);
    expect(selected()).toBe('Resumo1');
  });

  it('não tem Voltar', async () => {
    mockRoutes();
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(screen.queryByRole('link', { name: /Voltar|Quadro de/ })).toBeNull();
  });

  it('o cabeçalho traz o tipo, o ID, o selo e a descrição', async () => {
    mockRoutes();
    const { container } = render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    const header = within(container.querySelector('header') as HTMLElement);
    for (const text of ['Tarefa', 'TASK-02', 'em execução', 'Descrição']) expect(header.getByText(text)).toBeTruthy();
  });

  it('a faixa mostra estado, próximo passo e a pendência', async () => {
    mockRoutes({ 'TASK-02': { ...taskDetail({ status: 'awaiting_review' }), reviews: toReview } });
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    const band = screen.getByRole('region', { name: 'O essencial' });
    expect(band.textContent).toContain('0 de 1');
    expect(band.textContent).toContain('evidências conferidas');
    expect(within(band).getByText('1 a conferir')).toBeTruthy();
    fireEvent.click(within(band).getByRole('button', { name: 'Conferir 1 evidência' }));
    expect(window.location.pathname + window.location.search).toBe('/conferir?spec=SPEC-001&tarefa=TASK-02');
  });

  it('o cabeçalho mostra o ID da tarefa e a spec pai', async () => {
    mockRoutes();
    const { container } = render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    const link = within(container.querySelector('header') as HTMLElement).getByRole('link', { name: 'SPEC-001' });
    expect(link.getAttribute('href')).toBe('/specs/SPEC-001');
    expect(link.parentElement?.textContent).toBe('Spec SPEC-001 · Spec');
  });

  it('tarefa aguardando com tudo conferido diz conferi', async () => {
    mockRoutes({ 'TASK-02': { ...taskDetail({ status: 'awaiting_review' }), reviews: [{ name: 'a.txt', kind: 'automática', status: 'conferida', reason: '' }] } });
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    const band = within(screen.getByRole('region', { name: 'O essencial' }));
    expect(band.getByText('aguarda o agente')).toBeTruthy();
    expect(band.getByText('Evidências conferidas. A finalização começa com “conferi” no chat.')).toBeTruthy();
    expect(band.getByRole('button', { name: 'Copiar a frase “conferi”' })).toBeTruthy();
    expect(band.queryByRole('button', { name: /Conferir/ })).toBeNull();
  });

  it('tarefa aguardando com evidência não gerada não tem botão de conferir', async () => {
    mockRoutes({ 'TASK-02': { ...taskDetail({ status: 'awaiting_review' }), reviews: [{ name: 'a.txt', kind: 'automática', status: 'não gerada', reason: '' }] } });
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    const band = within(screen.getByRole('region', { name: 'O essencial' }));
    expect(band.getByText('Sem evidência a conferir: 1 evidência não gerada.')).toBeTruthy();
    expect(band.queryByRole('button', { name: /Conferir/ })).toBeNull();
  });

  it('tarefa aguardando com evidência recusada diz a correção', async () => {
    mockRoutes({ 'TASK-02': { ...taskDetail({ status: 'awaiting_review' }), reviews: [{ name: 'a.txt', kind: 'automática', status: 'recusada', reason: '' }] } });
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(within(screen.getByRole('region', { name: 'O essencial' })).getByText('1 evidência recusada. A correção começa com “conferi” no chat.')).toBeTruthy();
  });

  it('a tarefa bloqueada mostra o aviso entre o cabeçalho e a faixa', async () => {
    mockRoutes({ 'TASK-02': taskDetail({ status: 'blocked', waiting_reason: 'regressão' }) });
    const { container } = render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    const notice = container.querySelector('aside') as HTMLElement;
    expect(notice.textContent).toContain('Bloqueada');
    expect(notice.textContent).toContain('regressão');
    expect(follows(container.querySelector('header') as HTMLElement, notice)).toBe(true);
    expect(follows(notice, screen.getByRole('region', { name: 'O essencial' }))).toBe(true);
  });

  it('os dados trazem onda, dependências e cobertura', async () => {
    mockRoutes();
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    await screen.findByRole('navigation', { name: 'Tarefas da onda' });
    pick('Dados');
    const data = within(panel());
    for (const label of ['Onda', 'Depende de', 'Cobre', 'Perfil']) expect(data.getByText(label, { selector: 'dt' })).toBeTruthy();
    expect(data.getByText('Validação')).toBeTruthy();
    expect(data.getByRole('link', { name: 'TASK-01' }).getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-01');
    expect(data.getByRole('button', { name: 'RF-01' })).toBeTruthy();
  });

  it('a âncora #evidencias abre a aba Evidências', async () => {
    window.location.hash = '#evidencias';
    mockRoutes();
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(selected()).toBe('Evidências');
  });

  it('a âncora antiga #resumo abre a aba Resumo', async () => {
    window.location.hash = '#resumo';
    mockRoutes();
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(selected()).toBe('Resumo1');
    cleanup();
    window.location.hash = '#documento';
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(selected()).toBe('Resumo1');
  });

  it('a próxima a conferir abre a aba Evidências', async () => {
    mockRoutes({ 'TASK-03': { ...taskDetail({ id: 'TASK-03' }), reviews: toReview } });
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(selected()).toBe('Resumo1');
    fireEvent.click(await screen.findByRole('button', { name: 'Próxima a conferir' }));
    await waitFor(() => expect(selected()).toBe('Evidências'));
  });

  it('o resumo executivo continua em Markdown na aba Resumo', async () => {
    mockRoutes();
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(within(panel()).getByText('Texto executivo.')).toBeTruthy();
    expect(within(panel()).getByRole('heading', { level: 2, name: 'Resumo executivo' })).toBeTruthy();
  });

  it('a aba Mudanças só pede a diff quando é aberta', async () => {
    mockRoutes();
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    await screen.findByRole('navigation', { name: 'Tarefas da onda' });
    const diffCalls = () => vi.mocked(fetch).mock.calls.filter(([url]) => String(url).endsWith('/mudancas'));
    expect(diffCalls()).toHaveLength(0);
    pick('Mudanças');
    await waitFor(() => expect(diffCalls().length).toBeGreaterThan(0));
  });

  it('nenhum id se repete na página', async () => {
    mockRoutes({ 'TASK-02': { ...taskDetail(), loops: [loop], diff_reviews: [{ persona: 'dev', round: '1', date: '2026-11-30T15:00:00Z', diff_hash: 'abc', findings: [] }] } });
    const { container } = render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    for (const [name, text] of [['Resumo (1)', 'Resumo1'], ['Evidências', 'Evidências'], ['Mudanças', 'Mudanças'], ['Para o agente', 'Para o agente'], ['Condução e aval', 'Condução e aval'], ['Dados', 'Dados']]) {
      pick(name);
      expect(selected()).toBe(text);
      const ids = Array.from(container.querySelectorAll('[id]')).map((item) => item.id);
      expect(ids.length).toBeGreaterThan(5);
      expect(ids.filter((id, index) => ids.indexOf(id) !== index)).toEqual([]);
    }
  });

  it('sem violação de axe', async () => {
    mockRoutes();
    const { container } = render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    // O salto de h1 para h3 e a caixa sem nome da lista de critérios são do conteúdo da aba, não das abas.
    const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false }, 'heading-order': { enabled: false }, label: { enabled: false } } });
    expect(result.violations.map((item) => item.id)).toEqual([]);
  });

  it('aguardando conferência com evidência a conferir abre na aba Evidências', async () => {
    mockRoutes({ 'TASK-02': { ...taskDetail({ status: 'awaiting_review' }), reviews: toReview } });
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(selected()).toBe('Evidências1');
    expect(window.location.search).toBe('');
  });

  it('o parâmetro aba abre a aba da tarefa', async () => {
    history.replaceState(null, '', '/tarefas/SPEC-001/TASK-02?aba=mudancas');
    mockRoutes();
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(selected()).toBe('Mudanças');
    pick('Dados');
    expect(window.location.search).toBe('?aba=dados');
  });

  it('a âncora antiga #aval abre Condução e aval', async () => {
    window.location.hash = '#aval';
    mockRoutes();
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(selected()).toBe('Condução e aval');
  });

  it('as abas Resumo e Evidências mostram a contagem', async () => {
    mockRoutes({ 'TASK-02': { ...taskDetail(), reviews: [{ name: 'a.txt', kind: 'automática', status: 'conferida', reason: '' }, { name: 'b.txt', kind: 'automática', status: 'recusada', reason: 'x' }] } });
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    expect(screen.getByRole('tab', { name: 'Resumo (1)' }).textContent).toBe('Resumo1');
    expect(screen.getByRole('tab', { name: 'Evidências (2)' }).textContent).toBe('Evidências2');
    expect(screen.getByRole('tab', { name: 'Dados' }).textContent).toBe('Dados');
  });

  it('Para o agente tem as partes em pílulas de 32 px', async () => {
    mockRoutes();
    render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
    await ready();
    pick('Para o agente');
    const parts = screen.getByRole('tablist', { name: 'Partes do roteiro' });
    const items = within(parts).getAllByRole('tab');
    expect(items.map((tab) => tab.textContent)).toEqual(['Execução', 'Verificação', 'Registro de execução']);
    for (const tab of items) expect(tab.className).toMatch(/pill/);
    expect(screen.getByText('Passos.')).toBeTruthy();
    fireEvent.click(within(parts).getByRole('tab', { name: 'Verificação' }));
    expect(screen.getByText('Comandos.')).toBeTruthy();
    expect(screen.queryByText('Passos.')).toBeNull();
  });
});
