import { listOf, type SpecDetail, type TaskDetail } from '../../shared/api';
import type { ItemState } from '../../shared/item-page/item-state-band';
import { statusLabel } from '../../shared/status';
import { autonomyState } from '../spec/autonomy-panel';

const NO_AVAL = 'sem aval: o agente espera você a cada portão';
const NEXT_BY_STATUS: Record<string, string> = {
  pending: 'Aprovar a tarefa',
  approved: 'Executar a tarefa',
  queued: 'Executar a tarefa',
  in_progress: 'O agente executa a tarefa',
  awaiting_review: 'Conferir as evidências',
  executed: 'Finalizar a tarefa',
  validating: 'Validar a tarefa',
};

function nextOf(state: Record<string, string>): Pick<ItemState, 'nextLabel' | 'next'> {
  const waitingOn = listOf(state.waiting_on ?? '');
  if (['done', 'cancelled'].includes(state.status)) return { nextLabel: 'Fim', next: `Tarefa ${statusLabel(state.status)}` };
  if (state.status === 'blocked' || waitingOn.length > 0) {
    return { nextLabel: 'Parado', next: state.waiting_reason || (waitingOn.length > 0 ? `espera ${waitingOn.join(', ')}` : 'bloqueada') };
  }
  return { nextLabel: 'Próximo passo', next: NEXT_BY_STATUS[state.status] ?? statusLabel(state.status) };
}

/** A faixa "O essencial" da tarefa, derivada do que a API já entrega. */
export function taskState(detail: TaskDetail, spec: SpecDetail | null): ItemState {
  const { state } = detail;
  const reviews = detail.reviews ?? [];
  const toReview = reviews.filter((review) => review.status === 'a conferir').length;
  const active = Boolean(spec?.autonomy && autonomyState(spec.meta.status, spec.autonomy) === 'ativa');
  const label = statusLabel(state.status);
  return {
    progress: reviews.length ? { done: reviews.filter((review) => review.status === 'conferida').length, total: reviews.length, unit: 'evidências conferidas' } : null,
    status: `${label.charAt(0).toUpperCase()}${label.slice(1)}${active ? ' · andando sozinho' : ''}`,
    ...nextOf(state),
    aval: active && spec?.autonomy ? `aval da spec até ${spec.autonomy.ate}` : NO_AVAL,
    avalOn: active,
    blocked: state.status === 'blocked',
    wait: toReview > 0 ? { label: `Conferir ${toReview} evidência${toReview === 1 ? '' : 's'}`, section: 'evidencias' } : null,
  };
}
