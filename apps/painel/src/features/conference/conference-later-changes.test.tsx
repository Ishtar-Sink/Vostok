import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { acceptEvidence, withdrawReview } from '../../shared/api';
import { LATER, CURRENT, ALERT_409, COMPARED, SWAPPED, FIRST, SECOND, queueOf, detail, pathOf, mockApi, open, button, popover, confirm, accept, conflict } from './conference-later-fixture';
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

describe('Conferir na lista quando algo muda durante a visita', () => {
  it('com erro ao ler a tarefa ou evidência fora dela a lista oferece Pular', async () => {
    mockApi({ details: { [pathOf(FIRST)]: undefined as never, [pathOf(SECOND)]: detail(SECOND, { review: { id: 'EV-02' } }) } });
    render(<ConferencePage entry={LATER} version={0} />);
    fireEvent.click(await screen.findByRole('button', { name: 'Pular' }));
    await screen.findByText('Evidência fora da tarefa');
    fireEvent.click(button('Pular')!);
    expect(await screen.findByRole('heading', { name: 'Conferência incompleta' })).toBeTruthy();
  });

  it('imagem trocada durante a visita recarrega, limpa as marcas e avisa', async () => {
    const must = ['A tela abre.'];
    mockApi({ details: { [pathOf(FIRST)]: detail(FIRST, { must }) } });
    const view = await open();
    const image = () => screen.getByRole('img', { name: 'Evidência tela.png' }).getAttribute('src');
    const before = image();
    fireEvent.click(button('Ok')!);
    mockApi({ details: { [pathOf(FIRST)]: detail(FIRST, { must, review: { sha256: 'h2' } }) } });
    view.rerender(<ConferencePage entry={LATER} version={1} />);
    expect((await screen.findByRole('alert')).textContent).toBe(SWAPPED);
    expect(image()).not.toBe(before);
    expect(button('Aceitar')?.disabled).toBe(true);
    expect(screen.queryByRole('list', { name: COMPARED })).toBeNull();
  });

  it('o 409 de item que saiu da lista diz de qual evidência é', async () => {
    mockApi({ later: [queueOf(FIRST, SECOND), queueOf(SECOND)] });
    vi.mocked(acceptEvidence).mockResolvedValue(conflict);
    await open();
    accept();
    await screen.findByRole('heading', { name: 'Tela dois' });
    expect((await screen.findByRole('alert')).textContent).toBe(`SPEC-001 · TASK-01 · EV-01: ${ALERT_409}`);
  });

  it('sair e voltar à lista não repete o 409 antigo', async () => {
    mockApi();
    vi.mocked(acceptEvidence).mockResolvedValue(conflict);
    const view = await open();
    accept();
    await screen.findByText(ALERT_409);
    view.rerender(<ConferencePage entry={CURRENT} version={0} />);
    await screen.findByRole('heading', { name: 'Sem evidências a conferir' });
    view.rerender(<ConferencePage entry={LATER} version={0} />);
    await screen.findByRole('heading', { name: 'Tela um' });
    expect(screen.queryByText(ALERT_409)).toBeNull();
  });

  it('a fila atual com a spec arquivada mantém os botões de antes', async () => {
    const archived = detail(FIRST, { archived: true, status: 'awaiting_review', review: { status: 'a conferir', origin: '' } });
    mockApi({ current: queueOf(FIRST), details: { [pathOf(FIRST)]: archived } });
    await open('Tela um', CURRENT);
    expect([button('Recusar'), button('Aceitar'), button('Pular')].every(Boolean)).toBe(true);
  });

  it('o 409 ao retirar mostra a mensagem do servidor', async () => {
    mockApi({ details: { [pathOf(FIRST)]: detail(FIRST, { status: 'awaiting_review', review: { origin: 'painel' } }) } });
    vi.mocked(withdrawReview).mockResolvedValue(conflict);
    await open();
    fireEvent.click(button('Retirar conferência')!);
    fireEvent.input(within(popover('Retirar a decisão')).getByRole('textbox'), { target: { value: 'engano' } });
    confirm('Retirar a decisão', 'Retirar');
    await waitFor(() => expect(screen.getByRole('alert').textContent).toBe(ALERT_409));
  });
});
