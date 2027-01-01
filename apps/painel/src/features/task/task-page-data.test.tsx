import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { TaskPage } from './task-page';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });

const detail = { spec: 'SPEC-001', archived: false, state: { id: 'TASK-02', title: 'Criar a tela', description: 'Descrição da tarefa', status: 'awaiting_review', wave: '2', profile: 'padrao', persona: 'dev', model: 'haiku', depends_on: 'TASK-01', covers: 'RF-01', closes_after: 'TASK-09', waiting_on: 'TASK-01', waiting_reason: 'aguarda a TASK-01', approved_at: '2026-12-01T10:00:00Z', attempts: '1', tests_result: 'passed', regression_result: 'passed', evidence_result: 'pending' }, files: { executivo: '## R\nTexto executivo.', tecnico: '## T\nTexto técnico.', criterios: '## C\n- [ ] critério um', execucao: '## E\nPassos.', verificacao: '## V\nComandos.', registro: '## R\nLinhas.' }, evidence: [{ name: 'a.txt', path: 'x/a.txt', size: 1 }], manual_evidence: [], reviews: [{ id: 'EV-01', name: 'a.txt', kind: 'automática', status: 'a conferir', reason: '' }], diff_reviews: [{ persona: 'revisor', round: '1', date: '2026-12-02T10:00:00Z', diff_hash: 'abc', findings: [{ number: '1', severity: 'alta', location: 'a.rs', problem: 'Problema achado', suggestion: 's', decision: '' }] }], loops: [{ number: 1, date: '2026-12-05T20:00:00Z', signal: 'validacao-recusada', target: 'TASK-02', task: 'TASK-02', signature: '3f2a9c1b7d4e', count: 3, limit: 2, brake: true }] };
const spec = { meta: { id: 'SPEC-001', title: 'Spec de exemplo', status: 'planned' }, path: 'p', plan: true, markdown: '# S\n', tasks: [{ id: 'TASK-01', title: 'a', status: 'done', wave: '1', profile: 'padrao', covers: '' }, { id: 'TASK-02', title: 'b', status: 'awaiting_review', wave: '2', profile: 'padrao', covers: '' }], autonomy: { desde: 'approved', ate: 'implemented', motivo: 'm', data: '2026-12-01T10:00:00Z', regra: '', revogado: '' } };

beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function showModal() { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close() { this.removeAttribute('open'); };
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); history.replaceState(null, '', '/'); });

async function renderTask(state: object = {}) {
  vi.stubGlobal('fetch', vi.fn((url: string) => Promise.resolve(url.endsWith('/mudancas') ? json({ base: null, frozen: false, reason: 'nao_iniciada', files: [] }) : url.startsWith('/api/tarefas') ? json({ ...detail, state: { ...detail.state, ...state } }) : json(spec))));
  render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
  await screen.findByRole('heading', { level: 1, name: 'Criar a tela' });
}
const pick = async (name: string | RegExp) => fireEvent.click(await screen.findByRole('tab', { name }));

describe('dados da página da tarefa', () => {
  it('o cabeçalho traz a spec, o título e a descrição', async () => {
    await renderTask();
    expect(screen.getByRole('link', { name: 'SPEC-001' })).toBeTruthy();
    expect(screen.getByText('Descrição da tarefa')).toBeTruthy();
  });

  it('a tarefa do tipo historia mostra a marca Tarefa', async () => {
    await renderTask({ type: 'historia' });
    const header = screen.getByRole('heading', { level: 1 }).closest('header') as HTMLElement;
    expect(within(header).getByText('Tarefa')).toBeTruthy();
    expect(within(header).queryByText('História')).toBeNull();
  });

  it('o aviso Em espera aparece acima da faixa', async () => {
    await renderTask();
    expect(screen.getByText('Em espera')).toBeTruthy();
    expect(screen.getByText('aguarda a TASK-01')).toBeTruthy();
  });

  it('a faixa traz o aval da spec e o botão de conferir', async () => {
    await renderTask();
    expect(screen.getByText('aval da spec até implemented')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Conferir 1 evidência' })).toBeTruthy();
  });

  it('a barra da onda fica entre a faixa e as abas', async () => {
    await renderTask();
    const bar = screen.getByRole('navigation', { name: 'Tarefas da onda' });
    expect(bar.textContent).toContain('TASK-02 · Onda 2 · 1 de 1');
  });

  it('a aba Resumo traz o resumo, os detalhes técnicos e os critérios, com a contagem', async () => {
    await renderTask();
    await pick('Resumo (1)');
    for (const name of ['Resumo executivo', 'Detalhes técnicos', 'Critérios de conclusão']) expect(screen.getByRole('heading', { name })).toBeTruthy();
  });

  it('a aba Evidências traz a lista', async () => {
    await renderTask();
    await pick('Evidências (1)');
    expect(await screen.findByRole('button', { name: /a\.txt/ })).toBeTruthy();
  });

  it('a aba Mudanças traz a revisão da diff', async () => {
    await renderTask();
    await pick('Mudanças');
    expect((await screen.findAllByText(/revisor/)).length).toBeGreaterThan(0);
    expect(screen.getByText('Problema achado')).toBeTruthy();
  });

  it('a aba Para o agente traz Execução, Verificação e Registro', async () => {
    await renderTask();
    await pick('Para o agente');
    const tabs = within(screen.getByRole('tablist', { name: 'Partes do roteiro' })).getAllByRole('tab');
    expect(tabs.map((tab) => tab.textContent)).toEqual(['Execução', 'Verificação', 'Registro de execução']);
  });

  it('a aba Condução e aval traz o aval e as voltas', async () => {
    await renderTask();
    await pick('Condução e aval');
    expect(screen.getByText('Tarefa conduzida pelo aval da SPEC-001, até implementada.')).toBeTruthy();
    expect(screen.getByText('aval da spec até implementada')).toBeTruthy();
    expect(screen.getByText('Voltas detectadas')).toBeTruthy();
  });

  it('a aba Dados traz onda, espera, perfil, modelo, aprovação, tentativas e a validação', async () => {
    await renderTask();
    await pick('Dados');
    for (const label of ['Onda', 'Espera', 'Fecha depois de', 'Depende de', 'Cobre', 'Perfil', 'Persona', 'Modelo', 'Aprovada', 'Tentativas']) expect(screen.getByText(label, { selector: 'dt' })).toBeTruthy();
    for (const label of ['Testes', 'Regressão', 'Evidências']) expect(screen.getAllByText(label).length).toBeGreaterThan(0);
  });
});
