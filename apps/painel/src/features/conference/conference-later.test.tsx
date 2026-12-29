import axe from 'axe-core';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { acceptEvidence, rejectEvidence, withdrawReview } from '../../shared/api';
import { LATER, CURRENT, ALERT_409, DEFAULT_REJECT, REOPENS, COMPARED, print, FIRST, SECOND, QUICK, queueOf, EMPTY, detail, pathOf, mockApi, open, button, popover, keys, confirm, accept, reject, askReject, conflict, laterApplied, laterReads } from './conference-later-fixture';
import { ConferencePage } from './conference-page';

vi.mock('../../shared/api', async (original) => ({
  ...(await original<typeof import('../../shared/api')>()),
  acceptEvidence: vi.fn(),
  rejectEvidence: vi.fn(),
  withdrawReview: vi.fn(),
}));

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});

beforeEach(() => {
  window.history.pushState(null, '', '/conferir?lista=depois');
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('Conferir na lista para olhar depois', () => {
  it('a lista abre com o selo e o que a máquina comparou, com Recusar e Aceitar na tarefa concluída', async () => {
    mockApi();
    await open();
    expect(screen.getByText('Aprovada pela máquina')).toBeTruthy();
    expect(screen.getByRole('heading', { name: COMPARED })).toBeTruthy();
    expect(screen.queryByRole('heading', { name: 'Verificação automática' })).toBeNull();
    expect(within(screen.getByRole('group', { name: 'Posição na fila' })).getByText('Para olhar depois')).toBeTruthy();
    expect([button('Recusar'), button('Aceitar'), button('Pular')].every(Boolean)).toBe(true);
    expect(button('Retirar conferência')).toBeNull();
  });

  it('o print recusado de tarefa concluída abre com selo Recusada, Recusar e Aceitar', async () => {
    mockApi({ details: { [pathOf(FIRST)]: detail(FIRST, { review: { status: 'recusada', origin: 'chat', reason: 'cor errada' } }) } });
    vi.mocked(rejectEvidence).mockResolvedValue({ ok: true });
    await open();
    expect(screen.getByText('Recusada')).toBeTruthy();
    expect(screen.getByText(/Motivo: “cor errada”/)).toBeTruthy();
    expect(screen.getByRole('heading', { name: COMPARED })).toBeTruthy();
    expect([button('Recusar'), button('Aceitar')].every(Boolean)).toBe(true);
    expect(button('Retirar recusa')).toBeNull();
    expect(screen.queryByText('Aprovada pela máquina')).toBeNull();
    expect(askReject()).toContain(REOPENS);
    fireEvent.input(within(popover('Recusar a evidência')).getByRole('textbox'), { target: { value: 'falta o motivo' } });
    confirm('Recusar a evidência', 'Recusar');
    await screen.findByRole('heading', { name: 'Tela dois' });
    expect(rejectEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-01', 'EV-01', 'h1', 'falta o motivo');
  });

  it('o aceite com Deve só liga com os itens marcados e tira o print da fila', async () => {
    mockApi({ details: { [pathOf(FIRST)]: detail(FIRST, { must: ['A tela abre.', 'O título aparece.'] }) } });
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    await open();
    expect(button('Aceitar')?.disabled).toBe(true);
    for (const mark of screen.getAllByRole('button', { name: 'Ok' })) fireEvent.click(mark);
    expect(button('Aceitar')?.disabled).toBe(false);
    accept();
    await screen.findByRole('heading', { name: 'Tela dois' });
    expect(acceptEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-01', 'EV-01', 'h1', '', { '1': 'ok', '2': 'ok' });
    expect(screen.getByText('1 de 2 decididas')).toBeTruthy();
  });

  it('a recusa em tarefa concluída avisa que a tarefa reabre e grava o motivo', async () => {
    mockApi();
    vi.mocked(rejectEvidence).mockResolvedValue({ ok: true });
    await open();
    expect(askReject()).toContain(`${REOPENS} ${DEFAULT_REJECT}`);
    fireEvent.input(within(popover('Recusar a evidência')).getByRole('textbox'), { target: { value: 'falta o motivo' } });
    confirm('Recusar a evidência', 'Recusar');
    await screen.findByRole('heading', { name: 'Tela dois' });
    expect(rejectEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-01', 'EV-01', 'h1', 'falta o motivo');
  });

  it('em tarefa ainda aberta a recusa não fala em reabrir', async () => {
    mockApi({ details: { [pathOf(FIRST)]: detail(FIRST, { status: 'awaiting_review' }) } });
    await open();
    const text = askReject();
    expect(text).toContain(DEFAULT_REJECT);
    expect(text).not.toContain('reabre');
  });

  it('evidência trocada em tarefa concluída segue com os botões e sem itens', async () => {
    const changed = { ...FIRST, evidences: [{ ...print('Tela um'), verdict: null }] };
    mockApi({ later: [queueOf(changed)], details: { [pathOf(FIRST)]: detail(FIRST, { review: { status: 'a conferir', origin: '', reason: '' } }) } });
    await open();
    expect(screen.getByText(/A evidência mudou depois da conferência da máquina/)).toBeTruthy();
    expect(screen.queryByText('Aprovada pela máquina')).toBeNull();
    expect(screen.queryByRole('list', { name: COMPARED })).toBeNull();
    expect([button('Recusar'), button('Aceitar')].every(Boolean)).toBe(true);
  });

  it('a evidência que o usuário já decidiu não oferece decisão em tarefa concluída', async () => {
    mockApi({ details: { [pathOf(FIRST)]: detail(FIRST, { review: { origin: 'painel' } }) } });
    await open();
    expect(screen.getByText('Conferida')).toBeTruthy();
    expect([button('Recusar'), button('Aceitar'), button('Retirar conferência')]).toEqual([null, null, null]);
    fireEvent.keyDown(keys(), { key: 's' });
    await screen.findByRole('heading', { name: 'Tela dois' });
  });

  it('na tarefa arquivada a lista só oferece Pular', async () => {
    mockApi({ details: { [pathOf(FIRST)]: detail(FIRST, { archived: true, status: 'awaiting_review' }) } });
    await open();
    expect([button('Recusar'), button('Aceitar'), button('Retirar conferência')]).toEqual([null, null, null]);
    expect(button('Pular')).toBeTruthy();
    expect(screen.queryByText('Aprovada pela máquina')).toBeNull();
  });

  it('409 mostra a mensagem do servidor e lê a lista de novo', async () => {
    const fetchMock = mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue(conflict);
    await open();
    accept();
    await waitFor(() => expect(screen.getByRole('alert').textContent).toBe(ALERT_409));
    expect(laterReads(fetchMock)).toBe(2);
    expect(screen.getByRole('heading', { name: 'Tela um' })).toBeTruthy();
  });

  it('409 de spec arquivada com a lista vazia mostra a mensagem no encerramento', async () => {
    mockApi({ later: [queueOf(FIRST), EMPTY] });
    vi.mocked(acceptEvidence).mockResolvedValue(conflict);
    await open();
    accept();
    await screen.findByRole('heading', { name: 'Nenhum print para olhar depois' });
    expect(screen.getByText(ALERT_409)).toBeTruthy();
  });

  it('a avulsa lê a tarefa pelo próprio ID e o link não repete o QT', async () => {
    const fetchMock = mockApi({ later: [queueOf(QUICK)] });
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    await open('Rodapé');
    expect(fetchMock).toHaveBeenCalledWith('/api/tarefas/QT-001');
    const link = screen.getByRole('link', { name: 'QT-001' });
    expect(link.getAttribute('href')).toBe('/tarefas/QT-001');
    expect(askReject()).toContain('Recusar reabre a tarefa QT-001, que volta para execução. Motivo obrigatório');
    confirm('Recusar a evidência', 'Cancelar');
    accept();
    await waitFor(() => expect(acceptEvidence).toHaveBeenCalledWith('QT-001', 'QT-001', 'EV-01', 'h1', ''));
  });

  it('as teclas A e R decidem na lista', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    vi.mocked(rejectEvidence).mockResolvedValue({ ok: true });
    await open();
    fireEvent.keyDown(keys(), { key: 'a' });
    confirm('Aceitar a evidência', 'Aceitar');
    await screen.findByRole('heading', { name: 'Tela dois' });
    expect(acceptEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-01', 'EV-01', 'h1', '');
    fireEvent.keyDown(keys(), { key: 'r' });
    fireEvent.input(within(popover('Recusar a evidência')).getByRole('textbox'), { target: { value: 'sem o total' } });
    confirm('Recusar a evidência', 'Recusar');
    await waitFor(() => expect(rejectEvidence).toHaveBeenCalledWith('SPEC-001', 'TASK-02', 'EV-01', 'h1', 'sem o total'));
  });

  it('lista vazia diz que não há print para olhar depois', async () => {
    mockApi({ later: [EMPTY] });
    render(<ConferencePage entry={LATER} version={0} />);
    expect(await screen.findByRole('heading', { name: 'Nenhum print para olhar depois' })).toBeTruthy();
    expect(screen.queryByRole('heading', { name: 'Próximo passo' })).toBeNull();
  });

  it('erro ao ler a lista oferece tentar de novo', async () => {
    mockApi({ later: ['erro', queueOf(FIRST)] });
    render(<ConferencePage entry={LATER} version={0} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Tentar de novo' }));
    expect(await screen.findByRole('heading', { name: 'Tela um' })).toBeTruthy();
  });

  it('o fim da fila de conferência mostra o grupo Para olhar depois', async () => {
    mockApi();
    render(<ConferencePage entry={CURRENT} version={0} />);
    expect(await screen.findByRole('heading', { level: 3, name: 'Para olhar depois' })).toBeTruthy();
    const link = screen.getByRole('link', { name: /TASK-01/ });
    expect(link.getAttribute('href')).toBe('/conferir?lista=depois&spec=SPEC-001&tarefa=TASK-01');
    expect(link.textContent).toContain('SPEC-001 · TASK-01');
    expect(link.textContent).toContain('1 print');
    fireEvent.click(screen.getByRole('button', { name: 'Olhar agora' }));
    expect(window.location.search).toBe('?lista=depois');
  });

  it('o fim da fila sem prints não mostra o grupo', async () => {
    const fetchMock = mockApi({ later: [EMPTY] });
    render(<ConferencePage entry={CURRENT} version={0} />);
    await screen.findByRole('heading', { name: 'Sem evidências a conferir' });
    await laterApplied(fetchMock);
    expect(screen.queryByRole('heading', { name: 'Para olhar depois' })).toBeNull();
  });

  it('o fim da fila mostra o erro da lista sem perder o resultado', async () => {
    mockApi({ later: ['erro'], current: queueOf(FIRST), details: { [pathOf(FIRST)]: detail(FIRST, { status: 'awaiting_review', review: { status: 'a conferir', origin: '' } }) } });
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    await open('Tela um', CURRENT);
    accept();
    expect(await screen.findByText('Não foi possível ler os prints para olhar depois')).toBeTruthy();
    expect(screen.getByRole('list', { name: 'Resultado por tarefa' })).toBeTruthy();
  });

  it('a fila atual não mostra o que a máquina comparou mesmo com veredicto', async () => {
    mockApi({ current: queueOf(FIRST) });
    const view = await open('Tela um', CURRENT);
    expect(screen.queryByRole('heading', { name: COMPARED })).toBeNull();
    view.rerender(<ConferencePage entry={LATER} version={0} />);
    expect(await screen.findByRole('heading', { name: COMPARED })).toBeTruthy();
  });

  it('print sem arquivo em tarefa concluída só oferece Pular e chega ao encerramento', async () => {
    mockApi({ later: [queueOf(FIRST)], details: { [pathOf(FIRST)]: detail(FIRST, { missing: true, review: { status: 'não gerada', origin: '' } }) } });
    await open();
    expect([button('Recusar'), button('Aceitar')]).toEqual([null, null]);
    fireEvent.click(button('Pular')!);
    await screen.findByRole('heading', { name: 'Conferência incompleta' });
    expect(screen.getByText('Os prints pulados que ainda não foram decididos continuam na lista.')).toBeTruthy();
    expect(screen.getByText('pulada')).toBeTruthy();
  });

  it('o alerta do 409 some ao pular para o item seguinte', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue(conflict);
    await open();
    accept();
    await screen.findByText(ALERT_409);
    await screen.findByRole('heading', { name: 'Tela um' });
    fireEvent.click(button('Pular')!);
    await screen.findByRole('heading', { name: 'Tela dois' });
    expect(screen.queryByText(ALERT_409)).toBeNull();
  });

  it('a recusa feita antes do 409 continua no próximo passo', async () => {
    mockApi({ later: [queueOf(FIRST, SECOND), EMPTY] });
    vi.mocked(rejectEvidence).mockResolvedValue({ ok: true });
    vi.mocked(acceptEvidence).mockResolvedValue(conflict);
    await open();
    reject('falta o motivo');
    await screen.findByRole('heading', { name: 'Tela dois' });
    accept();
    await screen.findByRole('heading', { name: 'Nenhum print para olhar depois' });
    expect(screen.getByRole('heading', { name: 'Próximo passo' })).toBeTruthy();
    expect(screen.getByText('Avise o agente no chat. Ele corrige o que foi recusado.')).toBeTruthy();
    expect(screen.getByText('conferi a SPEC-001')).toBeTruthy();
  });

  it('depois de retirar a decisão o selo volta a A conferir', async () => {
    const details = { [pathOf(FIRST)]: detail(FIRST, { status: 'awaiting_review' }) };
    mockApi({ details });
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    vi.mocked(withdrawReview).mockResolvedValue({ ok: true });
    await open();
    accept();
    await screen.findByRole('heading', { name: 'Tela dois' });
    mockApi({ details: { [pathOf(FIRST)]: detail(FIRST, { status: 'awaiting_review', review: { origin: 'painel' } }) } });
    fireEvent.click(button('Anterior (←)')!);
    await screen.findByRole('heading', { name: 'Tela um' });
    fireEvent.click(button('Retirar conferência')!);
    fireEvent.input(within(popover('Retirar a decisão')).getByRole('textbox'), { target: { value: 'engano' } });
    mockApi({ details: { [pathOf(FIRST)]: detail(FIRST, { status: 'awaiting_review', review: { status: 'a conferir', origin: '' } }) } });
    confirm('Retirar a decisão', 'Retirar');
    await screen.findByText('Decisão retirada: a evidência volta para A conferir.');
    fireEvent.click(button('Próxima (→)')!);
    await screen.findByRole('heading', { name: 'Tela dois' });
    fireEvent.click(button('Anterior (←)')!);
    await screen.findByRole('heading', { name: 'Tela um' });
    expect(screen.getByText('A conferir')).toBeTruthy();
    expect(screen.queryByText('Aprovada pela máquina')).toBeNull();
    expect(screen.queryByRole('heading', { name: COMPARED })).toBeNull();
    expect([button('Recusar'), button('Aceitar')].every(Boolean)).toBe(true);
  });

  it('a tela da lista não tem violações no axe', async () => {
    mockApi();
    await open();
    expect(screen.getByRole('heading', { name: COMPARED })).toBeTruthy();
    const result = await axe.run(document.body, { rules: { 'color-contrast': { enabled: false } } });
    expect(result.violations).toEqual([]);
  });
});
