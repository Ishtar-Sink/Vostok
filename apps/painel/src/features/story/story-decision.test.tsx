import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import type { SpecDetail } from '../../shared/api';
import type { StoryDecided, StoryDecision, StoryDetail } from '../../shared/story-api';
import { HELD, READY, RESUME, specDetail } from './story-page-fixture';
import { StoryPage } from './story-page';

beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function showModal() { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close() { this.removeAttribute('open'); };
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); history.replaceState(null, '', '/'); });

const decision = (result: StoryDecision['result'], over: Partial<StoryDecision> = {}): StoryDecision => ({ result, at: '2026-01-08', version: 'v2', origin: 'painel', words: '', tasks: [], ...over });
const ACCEPTED: StoryDetail = { ...READY, state: 'accepted', decisions: [...READY.decisions, decision('accepted')] };
const REJECTED: StoryDetail = { ...READY, state: 'rejected', version: 'v3', decisions: [...READY.decisions, decision('rejected', { words: 'falta o total', tasks: ['TASK-02'] })] };
const decided = (story: StoryDetail, over: Partial<StoryDecided> = {}): StoryDecided => ({ ...story, spec_status: 'planned', released: [], reopened: [], ...over });
const answer = (body: unknown, status = 200) => new Response(typeof body === 'string' ? body : JSON.stringify(body), { status });

interface Server {
  detail: SpecDetail;
  post: Post;
  reads: number;
  sent: { url: string; body: unknown }[];
}
type Post = (server: Server) => Response | Promise<Response>;

/** Abre a página com um painel de mentira: `server.detail` é a próxima leitura e `server.post`, a resposta do envio. */
async function open(detail: SpecDetail, post: Post = () => answer('sem resposta preparada', 500)) {
  const server: Server = { detail, post, reads: 0, sent: [] };
  vi.stubGlobal('fetch', vi.fn((url: string, init?: RequestInit) => {
    if (init?.method === 'POST') {
      server.sent.push({ url, body: JSON.parse(init.body as string) });
      return Promise.resolve().then(() => server.post(server));
    }
    server.reads += 1;
    return Promise.resolve(answer(server.detail));
  }));
  const view = render(<StoryPage spec="SPEC-001" story="STO-01" version={0} />);
  await screen.findByRole('heading', { level: 1 });
  const refresh = (next: SpecDetail, version: number) => {
    server.detail = next;
    view.rerender(<StoryPage spec="SPEC-001" story="STO-01" version={version} />);
  };
  return { server, refresh };
}

const button = (name: string) => screen.getByRole<HTMLButtonElement>('button', { name });
const press = (name: string) => fireEvent.click(button(name));
const reason = () => screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'Motivo' });
const tasksGroup = () => within(screen.getByRole('group', { name: 'Tarefas a reabrir' }));
function accept() {
  press('Aceitar história');
  press('Confirmar aceite');
}
function fillRejection() {
  press('Recusar');
  fireEvent.change(reason(), { target: { value: '  falta o total  ' } });
  fireEvent.click(tasksGroup().getByRole('checkbox', { name: 'TASK-02 · Baixar a planilha' }));
}

describe('quem pode decidir', () => {
  it('os botões só aparecem na história pronta', async () => {
    await open(specDetail());
    expect(button('Aceitar história').disabled).toBe(false);
    expect(button('Recusar').disabled).toBe(false);
    for (const state of ['planned', 'held', 'in_progress', 'rejected', 'accepted', 'cancelled'] as const) {
      cleanup();
      await open(specDetail([{ ...READY, state }, HELD]));
      expect(screen.queryByRole('button', { name: /^(Aceitar história|Recusar)$/ })).toBeNull();
    }
  });

  it('a spec arquivada não tem botões', async () => {
    await open(specDetail([READY, HELD], { archived: true }));
    expect(screen.getByText('Spec arquivada: a história só pode ser lida.')).toBeTruthy();
    expect(screen.queryByRole('button', { name: /^(Aceitar história|Recusar)$/ })).toBeNull();
  });

  it('com bloqueio o aceite fica desligado e a recusa não', async () => {
    await open(specDetail([{ ...READY, blockers: ['TASK-02 EV-02 por conferir'] }, HELD]));
    expect(button('Aceitar história').disabled).toBe(true);
    expect(screen.getByText('Aceite bloqueado:')).toBeTruthy();
    expect(screen.getByText('TASK-02 EV-02 por conferir')).toBeTruthy();
    expect(button('Recusar').disabled).toBe(false);
  });
});

describe('confirmação do aceite', () => {
  it('a confirmação conta os prints não olhados e dá o link', async () => {
    const { server } = await open(specDetail());
    press('Aceitar história');
    const dialog = within(screen.getByRole('dialog', { name: 'Aceitar a STO-01?' }));
    expect(dialog.getByText('1 print aprovado pela máquina ainda não olhado.', { exact: false })).toBeTruthy();
    expect(dialog.getByRole('link', { name: 'Conferir os prints' }).getAttribute('href')).toBe('/conferir?lista=depois&spec=SPEC-001&tarefa=TASK-02&evidencia=EV-02');
    fireEvent.click(dialog.getByRole('button', { name: 'Cancelar' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(server.sent).toEqual([]);
  });

  it('na última história a confirmação diz que a spec será concluída', async () => {
    const last = 'É a última história: a spec será concluída.';
    const closed = { ...HELD, state: 'accepted' as const, tasks: HELD.tasks.map((task) => ({ ...task, status: 'done' })) };
    const detail = specDetail([READY, closed]);
    await open(detail);
    press('Aceitar história');
    expect(screen.getByText(last)).toBeTruthy();
    const loose = { ...detail.tasks[0], id: 'TASK-09', status: 'approved', story: undefined };
    for (const other of [specDetail(), { ...detail, tasks: [...detail.tasks, loose] }]) {
      cleanup();
      await open(other);
      press('Aceitar história');
      expect(screen.queryByText(last)).toBeNull();
    }
  });
});

describe('formulário de recusa', () => {
  it('a recusa só envia com motivo e tarefa', async () => {
    const { server } = await open(specDetail(), () => answer(decided(REJECTED)));
    press('Recusar');
    expect(button('Enviar recusa').disabled).toBe(true);
    expect(screen.getByText('Escreva o motivo e marque ao menos uma tarefa.')).toBeTruthy();
    fireEvent.click(tasksGroup().getByRole('checkbox', { name: /TASK-02/ }));
    fireEvent.change(reason(), { target: { value: '   ' } });
    expect(button('Enviar recusa').disabled).toBe(true);
    fireEvent.change(reason(), { target: { value: '  falta o total  ' } });
    fireEvent.click(tasksGroup().getByRole('checkbox', { name: /TASK-01/ }));
    expect(button('Enviar recusa').disabled).toBe(false);
    press('Enviar recusa');
    await screen.findByText('Recusa gravada.');
    expect(server.sent).toEqual([{ url: '/api/specs/SPEC-001/historias/STO-01/recusar', body: { versao: 'v2', motivo: 'falta o total', tarefas: ['TASK-01', 'TASK-02'] } }]);
  });

  it('o formulário lista só as tarefas concluídas', async () => {
    await open(specDetail());
    press('Recusar');
    expect(tasksGroup().getAllByRole('checkbox')).toHaveLength(2);
    expect(tasksGroup().queryByText(/TASK-03/)).toBeNull();
  });
});

describe('depois de gravar', () => {
  it('depois do aceite mostra o que liberou e a frase para copiar', async () => {
    const { server } = await open(specDetail(), () => answer(decided(ACCEPTED, { released: ['STO-02'], spec_status: 'implemented' })));
    accept();
    expect(await screen.findByText('Aceite gravado.')).toBeTruthy();
    expect(server.sent).toEqual([{ url: '/api/specs/SPEC-001/historias/STO-01/aceitar', body: { versao: 'v2' } }]);
    expect(screen.getByText('Liberada: STO-02')).toBeTruthy();
    expect(screen.getByText('A spec foi concluída.')).toBeTruthy();
    expect(screen.getByText(RESUME)).toBeTruthy();
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } });
    press('Copiar a frase para continuar');
    expect(writeText).toHaveBeenCalledWith(RESUME);
    // a leitura atrasada ainda traz a história pronta, e os botões não voltam
    await waitFor(() => expect(server.reads).toBe(2));
    expect(screen.queryByRole('button', { name: 'Aceitar história' })).toBeNull();
  });

  it('depois da recusa mostra as tarefas reabertas', async () => {
    await open(specDetail(), () => answer(decided(REJECTED, { reopened: ['TASK-02'] })));
    fillRejection();
    press('Enviar recusa');
    expect(await screen.findByText('Recusa gravada.')).toBeTruthy();
    expect(screen.getByText('Tarefas reabertas: TASK-02')).toBeTruthy();
    expect(screen.queryByRole('textbox', { name: 'Motivo' })).toBeNull();
    cleanup();
    await open(specDetail([REJECTED, HELD]));
    expect(screen.getByText('Tarefas reabertas: TASK-02')).toBeTruthy();
    expect(screen.getByText(RESUME)).toBeTruthy();
  });

  it('a história pronta de novo volta a ter os botões, mesmo com a mesma versão', async () => {
    const { server, refresh } = await open(specDetail(), () => answer(decided(REJECTED, { reopened: ['TASK-02'] })));
    fillRejection();
    press('Enviar recusa');
    await screen.findByText('Recusa gravada.');
    await waitFor(() => expect(server.reads).toBe(2));
    expect(screen.queryByRole('button', { name: 'Recusar' })).toBeNull();
    refresh(specDetail([{ ...READY, decisions: REJECTED.decisions }, HELD]), 1);
    expect(await screen.findByRole('button', { name: 'Aceitar história' })).toBeTruthy();
    expect(screen.queryByText('Recusa gravada.')).toBeNull();
    press('Recusar');
    expect(reason().value).toBe('');
  });

  it('a decisão seguinte, feita fora da página, troca o resultado mostrado', async () => {
    const { server, refresh } = await open(specDetail(), () => answer(decided(REJECTED, { reopened: ['TASK-02'] })));
    fillRejection();
    press('Enviar recusa');
    await screen.findByText('Recusa gravada.');
    await waitFor(() => expect(server.reads).toBe(2));
    const accepted: StoryDecision = { result: 'accepted', at: '2026-01-09', version: 'v3', origin: 'chat', words: 'aceito', tasks: [] };
    refresh(specDetail([{ ...READY, state: 'accepted', decisions: [...REJECTED.decisions, accepted] }, HELD]), 1);
    expect(await screen.findByText('Aceite gravado.')).toBeTruthy();
    expect(screen.queryByText('Recusa gravada.')).toBeNull();
    expect(screen.queryByText(/Tarefas reabertas/)).toBeNull();
  });
});

describe('falhas do envio', () => {
  /** Recusa com a falha dada e devolve o servidor depois de a mensagem aparecer. */
  async function failWith(post: Post, message: string | RegExp) {
    const { server } = await open(specDetail(), post);
    fillRejection();
    press('Enviar recusa');
    expect((await screen.findByRole('alert')).textContent).toMatch(message);
    return server;
  }
  const keepsDraft = () => {
    expect(reason().value).toBe('  falta o total  ');
    expect(tasksGroup().getByRole<HTMLInputElement>('checkbox', { name: /TASK-02/ }).checked).toBe(true);
  };

  it('o 400 mostra a mensagem no formulário', async () => {
    const server = await failWith(() => answer('o motivo passou do limite', 400), /^o motivo passou do limite$/);
    expect(within(screen.getByRole('group', { name: 'Recusar a história' })).getByRole('alert')).toBeTruthy();
    keepsDraft();
    expect(server.reads).toBe(1);
  });

  it('o 403 pede para recarregar', async () => {
    const server = await failWith(() => answer('token', 403), /^O painel recusou a gravação: recarregue a página\.$/);
    keepsDraft();
    expect(server.reads).toBe(1);
  });

  it('o 404 diz que a história não existe mais', async () => {
    const server = await failWith((panel) => {
      panel.detail = specDetail([HELD]);
      return answer('história ausente', 404);
    }, /^Esta história não existe mais\.$/);
    await waitFor(() => expect(server.reads).toBe(2));
    expect(await screen.findByText('Esta história não existe mais')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Enviar recusa' })).toBeNull();
    keepsDraft();
  });

  it('o 409 recarrega e mantém o motivo', async () => {
    const server = await failWith((panel) => {
      panel.detail = specDetail([{ ...READY, state: 'in_progress' }, HELD]);
      return answer('a versão mudou', 409);
    }, /^A história mudou e nada foi gravado\. Confira de novo antes de decidir\. a versão mudou$/);
    await waitFor(() => expect(server.reads).toBe(2));
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Enviar recusa' })).toBeNull());
    keepsDraft();
  });

  it('o 500 recarrega e mantém o motivo', async () => {
    const server = await failWith((panel) => {
      panel.detail = specDetail([{ ...READY, state: 'rejected' }, HELD]);
      return answer('disco cheio', 500);
    }, /^O painel não concluiu a gravação\. Confira o que ficou gravado antes de repetir\. disco cheio$/);
    await waitFor(() => expect(server.reads).toBe(2));
    keepsDraft();
    expect(button('Enviar recusa').disabled).toBe(false);
  });

  it('sem conexão mantém o motivo e permite repetir', async () => {
    const server = await failWith(() => Promise.reject(new TypeError('Failed to fetch')), /^Sem conexão com o painel\. O texto escrito continua aqui; repita o envio\.$/);
    keepsDraft();
    expect(server.reads).toBe(1);
    server.post = () => answer(decided(REJECTED, { reopened: ['TASK-02'] }));
    press('Enviar recusa');
    expect(await screen.findByText('Recusa gravada.')).toBeTruthy();
    expect(server.sent).toHaveLength(2);
  });

  it('spec não marcada oferece reenviar o aceite', async () => {
    const closed = { ...HELD, state: 'cancelled' as const, tasks: [] };
    const { server } = await open(specDetail([READY, closed]), (panel) => {
      panel.detail = specDetail([ACCEPTED, closed]);
      return answer('a spec não pôde ser marcada', 500);
    });
    accept();
    expect((await screen.findByRole('alert')).textContent).toBe('O painel não concluiu a gravação. Confira o que ficou gravado antes de repetir. a spec não pôde ser marcada');
    expect(await screen.findByText('A spec ainda não foi marcada como concluída.')).toBeTruthy();
    server.post = () => answer(decided(ACCEPTED, { spec_status: 'implemented' }));
    press('Reenviar o aceite');
    expect(await screen.findByText('A spec foi concluída.')).toBeTruthy();
    expect(server.sent).toHaveLength(2);
    cleanup();
    await open(specDetail([ACCEPTED, HELD]));
    expect(screen.queryByRole('button', { name: 'Reenviar o aceite' })).toBeNull();
  });
});
