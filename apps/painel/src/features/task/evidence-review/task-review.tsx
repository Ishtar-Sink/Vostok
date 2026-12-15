import { useConferenceQueue } from '../../../shared/review-queue-api';
import { navigate } from '../../../shared/router';
import { conferenceHref } from '../../../shared/work-address';
import { EvidenceReview, type EvidenceReviewProps } from './evidence-review';

/** Versão fixa: a fila é lida uma vez, ao abrir o visor. */
const QUEUE_VERSION = 0;

/** O visor aberto pela página da tarefa, com "Continuar na fila" enquanto a fila tem itens. */
export function TaskReview(props: Omit<EvidenceReviewProps, 'queue' | 'onContinueQueue'>) {
  const queue = useConferenceQueue(QUEUE_VERSION);
  const queueHasItems = queue.kind === 'ready' && queue.data.total > 0;
  const continueQueue = () => navigate(conferenceHref({ spec: props.spec, task: props.task }));

  return <EvidenceReview {...props} onContinueQueue={queueHasItems ? continueQueue : undefined} />;
}
