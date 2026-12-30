import { listOf, type SpecDetail, type TaskDetail } from '../../shared/api';
import { blockedTests, blockedTestsText, CHAT_ACTION_NOTE, reviewsOf, taskPendency } from '../../shared/attention';
import type { ItemNotice } from '../../shared/item-page/item-notices';
import type { ItemState } from '../../shared/item-page/item-state-band';
import type { EvidenceCounts } from '../../shared/task-summary';
import { statusLabel } from '../../shared/status';
import { conferenceHref } from '../../shared/work-address';
import { autonomyState } from '../spec/autonomy-panel';

const AGENT_NEXT = 'O agente continua a tarefa';
const UNBLOCK_NEXT = 'Retirar o bloqueio do teste manual';
const CONFERI_COPY = 'conferi';
const REVIEW_NOTE = 'A finalização depende da conferência.';
const NO_REVIEW_STATUS = 'Aguardando conferência, sem evidência a conferir';
const NO_AVAL = 'sem aval: confirmação a cada portão';
const NEXT_BY_STATUS: Record<string, string> = {
  pending: 'Aprovar a tarefa',
  approved: 'Executar a tarefa',
  queued: 'Executar a tarefa',
  in_progress: 'O agente executa a tarefa',
  awaiting_review: 'Conferir as evidências',
  executed: 'Finalizar a tarefa',
  validating: 'Validar a tarefa',
};

function nextOf(state: Record<string, string>, counts: EvidenceCounts): Pick<ItemState, 'nextLabel' | 'next'> {
  const waitingOn = listOf(state.waiting_on ?? '');
  if (['done', 'cancelled', 'promoted'].includes(state.status)) return { nextLabel: 'Fim', next: `Tarefa ${statusLabel(state.status)}` };
  if (state.status === 'blocked' || waitingOn.length > 0) {
    return { nextLabel: 'Parado', next: state.waiting_reason || (waitingOn.length > 0 ? `espera ${waitingOn.join(', ')}` : 'bloqueada') };
  }
  if (state.status === 'awaiting_review' && counts.a_conferir === 0) {
    return { nextLabel: 'Próximo passo', next: counts.bloqueadas ? UNBLOCK_NEXT : AGENT_NEXT };
  }
  return { nextLabel: 'Próximo passo', next: NEXT_BY_STATUS[state.status] ?? statusLabel(state.status) };
}

const REVIEW_STATUS_KEY: Record<string, keyof EvidenceCounts> = {
  'a conferir': 'a_conferir',
  'falta testar': 'a_conferir',
  bloqueada: 'bloqueadas',
  'não gerada': 'nao_geradas',
  recusada: 'recusadas',
  conferida: 'conferidas',
};

/** Contagem de evidências por conferência; a CLI anterior à SPEC-117 não manda `evidence_counts`. */
export function evidenceCounts(detail: TaskDetail): EvidenceCounts {
  if (detail.evidence_counts) return detail.evidence_counts;
  const counts: EvidenceCounts = { a_conferir: 0, nao_geradas: 0, recusadas: 0, conferidas: 0 };
  for (const review of detail.reviews ?? []) {
    const key = REVIEW_STATUS_KEY[review.status];
    if (key) counts[key] = (counts[key] ?? 0) + 1;
  }
  return counts;
}

/** Os avisos acima da faixa: bloqueada ou, só sem bloqueio, em espera. */
export function taskNotices(state: Record<string, string>): ItemNotice[] {
  if (state.status === 'blocked') return [{ tone: 'warning', title: 'Bloqueada', text: state.waiting_reason || 'A tarefa está bloqueada.' }];
  const waitingOn = listOf(state.waiting_on ?? '');
  if (waitingOn.length === 0) return [];
  return [{ tone: 'info', title: 'Em espera', text: `Espera ${waitingOn.join(', ')}${state.waiting_reason ? `: ${state.waiting_reason}` : ''}` }];
}

const noun = (count: number, one: string, many: string) => `${count} ${count === 1 ? one : many}`;

/** As frases sob a pendência: onde agir na aprovação e, aguardando conferência, o que falta para finalizar. */
function notesOf(status: string, counts: EvidenceCounts): { notes: string[]; copy?: string } {
  if (status === 'pending' || status === 'executed') return { notes: [CHAT_ACTION_NOTE] };
  if (status !== 'awaiting_review') return { notes: [] };
  if (counts.a_conferir > 0) return { notes: [REVIEW_NOTE] };
  const blocked = blockedTests({ status, evidence_counts: counts });
  if (blocked > 0 && counts.recusadas === 0) return { notes: [`${blockedTestsText(blocked)}. O teste volta depois de retirar o bloqueio.`] };
  if (counts.nao_geradas > 0) return { notes: [`Sem evidência a conferir: ${noun(counts.nao_geradas, 'evidência não gerada', 'evidências não geradas')}.`] };
  if (counts.recusadas > 0) return { notes: [`${noun(counts.recusadas, 'evidência recusada', 'evidências recusadas')}. A correção começa com “conferi” no chat.`], copy: CONFERI_COPY };
  return { notes: ['Evidências conferidas. A finalização começa com “conferi” no chat.'], copy: CONFERI_COPY };
}

/** A conferência abre na fila; fora de "aguardando conferência" e na avulsa, a tarefa não está nela, e o botão mostra a aba Evidências. */
function waitOf({ spec, state }: TaskDetail, toReview: number): ItemState['wait'] {
  if (toReview === 0) return null;
  const label = `Conferir ${toReview} evidência${toReview === 1 ? '' : 's'}`;
  return state.status === 'awaiting_review' && spec ? { label, href: conferenceHref({ spec, task: state.id }) } : { label, section: 'evidencias' };
}

/** A faixa "O essencial" da tarefa, derivada do que a API já entrega. */
export function taskState(detail: TaskDetail, spec: SpecDetail | null): ItemState {
  const { state } = detail;
  const reviews = detail.reviews ?? [];
  const counts = evidenceCounts(detail);
  const toReview = reviewsOf({ status: state.status, evidence_counts: counts });
  const { notes, copy } = notesOf(state.status, counts);
  const active = Boolean(spec?.autonomy && autonomyState(spec.meta.status, spec.autonomy) === 'ativa');
  const label = state.status === 'awaiting_review' && toReview === 0 ? NO_REVIEW_STATUS : statusLabel(state.status);
  return {
    progress: reviews.length ? { done: reviews.filter((review) => review.status === 'conferida').length, total: reviews.length, unit: 'evidências conferidas' } : null,
    status: `${label.charAt(0).toUpperCase()}${label.slice(1)}${active ? ' · condução autônoma' : ''}`,
    ...nextOf(state, counts),
    aval: active && spec?.autonomy ? `aval da spec até ${spec.autonomy.ate}` : NO_AVAL,
    avalOn: active,
    blocked: state.status === 'blocked',
    pendency: taskPendency({ status: state.status, evidence_counts: counts })?.text ?? '',
    pendencyNotes: notes,
    copy,
    wait: waitOf(detail, toReview),
  };
}
