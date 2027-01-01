import type { SpecDetail, TaskSummary } from '../../shared/api';
import { CHAT_ACTION_NOTE, reviewsOf, specPendency } from '../../shared/attention';
import type { ItemNotice } from '../../shared/item-page/item-notices';
import type { ItemState } from '../../shared/item-page/item-state-band';
import { countedTasks, statusLabel } from '../../shared/status';
import { conferenceHref } from '../../shared/work-address';
import { autonomyState } from './autonomy-panel';

const DRAFT_STATUS = 'Rascunho, sem refinamento';
const CLOSED = ['implemented', 'archived', 'cancelled'];
const NO_AVAL = 'sem aval: confirmação a cada portão';
const NEXT_BY_STATUS: Record<string, string> = {
  draft: 'Refinar a spec',
  refined: 'Aprovar a spec',
  approved: 'Planejar as tarefas',
  planned: 'Aprovar o plano',
};

const taskNumber = (id: string) => Number(id.replace(/\D/g, ''));

function byWave(a: TaskSummary, b: TaskSummary): number {
  const wave = (Number(a.wave) || Infinity) - (Number(b.wave) || Infinity);
  return wave === 0 || Number.isNaN(wave) ? taskNumber(a.id) - taskNumber(b.id) : wave;
}

/** A primeira tarefa bloqueada pela ordem das ondas: a da célula Parado e a do botão Abrir. */
function firstBlocked(counted: TaskSummary[]): TaskSummary | undefined {
  return counted.filter((task) => task.status === 'blocked').sort(byWave)[0];
}

function nextOf(data: SpecDetail, counted: TaskSummary[]): Pick<ItemState, 'nextLabel' | 'next'> {
  const { status } = data.meta;
  if (CLOSED.includes(status)) return { nextLabel: 'Fim', next: `Spec ${statusLabel(status)}` };
  const blocked = firstBlocked(counted);
  if (blocked) return { nextLabel: 'Parado', next: `${blocked.id} bloqueada` };
  const open = counted.filter((task) => task.status !== 'done').sort(byWave)[0];
  if (open) return { nextLabel: 'Próximo passo', next: `${open.id} · ${statusLabel(open.status)}${open.wave ? ` (onda ${open.wave})` : ''}` };
  if (counted.length > 0) return { nextLabel: 'Fim', next: 'Todas as tarefas concluídas' };
  return { nextLabel: 'Próximo passo', next: NEXT_BY_STATUS[status] ?? statusLabel(status) };
}

function avalOf(data: SpecDetail): { aval: string; on: boolean } {
  if (!data.autonomy) return { aval: NO_AVAL, on: false };
  const state = autonomyState(data.meta.status, data.autonomy);
  if (state === 'ativa') return { aval: `aval até ${data.autonomy.ate}`, on: true };
  return { aval: state === 'encerrada' ? 'aval encerrado' : 'aval revogado', on: false };
}

function waitOf(data: SpecDetail): ItemState['wait'] {
  const reviewing = data.tasks.filter((task) => reviewsOf(task) > 0);
  const reviews = reviewing.reduce((sum, task) => sum + reviewsOf(task), 0);
  if (reviews === 0) return null;
  const queued = reviewing.some((task) => task.status === 'awaiting_review');
  const href = queued ? conferenceHref({ spec: data.meta.id }) : `/tarefas/${data.meta.id}/${reviewing[0].id}#evidencias`;
  return { label: `Conferir ${reviews} evidência${reviews === 1 ? '' : 's'}`, href };
}

/** Os avisos acima da faixa: o plano ficou para trás da spec e as histórias não puderam ser lidas. */
export function specNotices(data: Pick<SpecDetail, 'plan' | 'plan_outdated' | 'stories_error'>): ItemNotice[] {
  const notices: ItemNotice[] = [];
  if (data.plan && data.plan_outdated) notices.push({ tone: 'warning', title: 'Plano desatualizado', text: 'A spec mudou depois do plano.' });
  if (data.stories_error) notices.push({ tone: 'warning', title: 'Histórias não puderam ser lidas', text: data.stories_error });
  return notices;
}

/** A faixa "O essencial" da spec, derivada do que a API já entrega. */
export function specState(data: SpecDetail): ItemState {
  const counted = countedTasks(data.tasks);
  const done = counted.filter((task) => task.status === 'done').length;
  const { aval, on } = avalOf(data);
  const blocked = firstBlocked(counted);
  const label = data.meta.status === 'draft' ? DRAFT_STATUS : statusLabel(data.meta.status);
  const pendency = specPendency(data);
  const running = data.autonomy && autonomyState(data.meta.status, data.autonomy) === 'ativa';
  return {
    progress: counted.length ? { done, total: counted.length, unit: 'tarefas' } : null,
    status: `${label.charAt(0).toUpperCase()}${label.slice(1)}${running ? ' · condução autônoma' : ''}`,
    ...nextOf(data, counted),
    aval,
    avalOn: on,
    blocked: blocked !== undefined,
    pendency: pendency?.text ?? '',
    pendencyNotes: blocked?.waiting_reason ? [blocked.waiting_reason] : pendency?.kind === 'approval' ? [CHAT_ACTION_NOTE] : undefined,
    open: blocked ? { label: `Abrir ${blocked.id}`, href: `/tarefas/${data.meta.id}/${blocked.id}` } : undefined,
    wait: waitOf(data),
  };
}
