import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { expect, vi } from 'vitest';
import type { EvidenceReview, TaskDetail } from '../../shared/api';
import { LATER_URL, type ConferenceEvidence, type ConferenceQueue, type ConferenceTask } from '../../shared/review-queue-api';
import { ConferencePage } from './conference-page';

export const LATER = { spec: null, task: null, evidence: null, later: true as const };
export const CURRENT = { spec: null, task: null, evidence: null };
export const ALERT_409 = 'A evidência mudou depois de aberta: confira de novo.';
export const DEFAULT_REJECT = 'Motivo obrigatório: é o que o agente corrige.';
export const REOPENS = 'Recusar reabre a tarefa TASK-01, que volta para execução. Se a spec já foi entregue, ela volta a planejada.';
export const COMPARED = 'O que a máquina comparou';
export const SWAPPED = 'A imagem mudou depois de aberta. Confira a nova antes de decidir.';

export const print = (title: string): ConferenceEvidence => ({
  id: 'EV-01',
  title,
  type: 'print',
  notes: {},
  hash: 'h1',
  verdict: { resultado: 'passou', oraculo: 'estrutura', itens: [{ campo: 'Trecho', texto: title, passou: true, linha: 2 }] },
});

export const queued = (spec: string, task: string, title: string): ConferenceTask => ({ spec, spec_title: 'Painel', task, task_title: `Tarefa ${title}`, evidences: [print(title)] });

export const FIRST = queued('SPEC-001', 'TASK-01', 'Tela um');
export const SECOND = queued('SPEC-001', 'TASK-02', 'Tela dois');
export const QUICK = queued('QT-001', 'QT-001', 'Rodapé');
export const queueOf = (...tasks: ConferenceTask[]): ConferenceQueue => ({ total: tasks.length, tasks });
export const EMPTY = queueOf();

export interface DetailOptions {
  status?: string;
  review?: Partial<EvidenceReview>;
  must?: string[];
  archived?: boolean;
  missing?: boolean;
}

export function detail({ spec, task, evidences }: ConferenceTask, options: DetailOptions = {}): TaskDetail {
  const must = options.must ? `\n  - Deve:\n${options.must.map((item, index) => `    ${index + 1}. ${item}`).join('\n')}` : '';
  const review: EvidenceReview = { id: 'EV-01', name: 'tela.png', kind: 'print', status: 'conferida', origin: 'oraculo', reason: 'aprovada pela máquina', sha256: 'h1', ...options.review };
  return {
    spec: spec === task ? null : spec,
    state: { id: task, status: options.status ?? 'done' },
    files: { verificacao: `### Evidências\n\n- \`tela.png\` (print): \`true\`\n  - Título: ${evidences[0].title}${must}\n` },
    evidence: options.missing ? [] : [{ name: 'tela.png', path: `x/${task}/tela.png`, size: 100 }],
    reviews: [review],
    archived: options.archived,
  };
}

export const pathOf = ({ spec, task }: ConferenceTask) => (spec === task ? `/api/tarefas/${task}` : `/api/tarefas/${spec}/${task}`);

export interface Served {
  /** Uma resposta por leitura da lista; a última vale para as seguintes. */
  later?: (ConferenceQueue | 'erro')[];
  current?: ConferenceQueue;
  details?: Record<string, TaskDetail>;
}

export function mockApi({ later = [queueOf(FIRST, SECOND)], current = EMPTY, details = {} }: Served = {}) {
  const all: Record<string, TaskDetail> = Object.fromEntries([FIRST, SECOND, QUICK].map((task) => [pathOf(task), detail(task)]));
  Object.assign(all, details);
  let reads = 0;
  const fetchMock = vi.fn((url: string) => {
    if (url === LATER_URL) {
      const answer = later[Math.min(reads++, later.length - 1)];
      return Promise.resolve(answer === 'erro' ? new Response('', { status: 500 }) : Response.json(answer));
    }
    if (url === '/api/conferencia') return Promise.resolve(Response.json(current));
    if (url === '/api/visao') return Promise.resolve(Response.json({ project: 'Exemplo', specs: [], archived: [] }));
    if (url === '/api/perguntas') return Promise.resolve(Response.json({ escopos: [] }));
    if (all[url]) return Promise.resolve(Response.json(all[url]));
    return Promise.resolve(new Response(''));
  });
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

export const open = async (title = 'Tela um', entry: typeof LATER | typeof CURRENT = LATER) => {
  const view = render(<ConferencePage entry={entry} version={0} />);
  await screen.findByRole('heading', { name: title });
  return view;
};
export const button = (name: string) => screen.queryByRole('button', { name }) as HTMLButtonElement | null;
export const popover = (name: string) => screen.getByRole('dialog', { name });
export const keys = () => screen.getByRole('region', { name: 'Conferência de evidências' }).querySelector<HTMLElement>('[tabindex="-1"]')!;
export const confirm = (title: string, name: string) => fireEvent.click(within(popover(title)).getByRole('button', { name }));

export function accept() {
  fireEvent.click(button('Aceitar')!);
  confirm('Aceitar a evidência', 'Aceitar');
}

export function reject(reason: string) {
  fireEvent.click(button('Recusar')!);
  fireEvent.input(within(popover('Recusar a evidência')).getByRole('textbox'), { target: { value: reason } });
  confirm('Recusar a evidência', 'Recusar');
}

export function askReject(): string {
  fireEvent.click(button('Recusar')!);
  return popover('Recusar a evidência').textContent ?? '';
}

export const conflict = { ok: false as const, status: 409, message: 'genérica', served: ALERT_409 };
/** Espera a resposta da lista chegar à tela, para a ausência do grupo não passar antes da hora. */
export async function laterApplied(fetchMock: ReturnType<typeof mockApi>) {
  const asked = () => fetchMock.mock.calls.findIndex(([url]) => url === LATER_URL);
  await waitFor(() => expect(asked()).toBeGreaterThanOrEqual(0));
  const response = await fetchMock.mock.results[asked()].value;
  await waitFor(() => expect(response.bodyUsed).toBe(true));
  await act(() => new Promise((resolve) => setTimeout(resolve)));
}
export const laterReads = (fetchMock: ReturnType<typeof mockApi>) => fetchMock.mock.calls.filter(([url]) => url === LATER_URL).length;
