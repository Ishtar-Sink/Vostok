import { useEffect, useRef, type ComponentProps } from 'react';
import { useResource, type TaskDetail } from '../../shared/api';
import { taskPath } from '../../shared/work-address';
import { Button, ErrorState, LoadingState } from '../../ui';
import { evidenceEntries } from '../task/evidence-list/evidence-items';
import { ReviewViewer, type LaterReview, type QueueNavigation } from '../task/evidence-review/review-viewer';
import type { QueueItem } from './conference-queue';
import styles from './conference-page.module.css';

export interface ConferenceEvidenceProps {
  item: QueueItem;
  version: number;
  queue: QueueNavigation;
  taskTitle: string;
  onClose: () => void;
  later?: LaterReview;
  /** A visita é da lista para olhar depois, mesmo no item que já saiu dela. */
  listed?: boolean;
}

type FailureProps = ComponentProps<typeof ErrorState> & { onSkip?: () => void };

/** O erro da evidência; na lista, sem o visor, o Pular é o único jeito de seguir. */
function Failure({ onSkip, ...error }: FailureProps) {
  return (
    <div className={styles.state}>
      <ErrorState {...error} />
      {onSkip ? (
        <Button variant="ghost" onClick={onSkip}>
          Pular
        </Button>
      ) : null}
    </div>
  );
}

/** A evidência atual da fila, lida da tarefa dela e aberta no mesmo visor da conferência da tarefa. */
export function ConferenceEvidence({ item, version, queue, taskTitle, onClose, later, listed }: ConferenceEvidenceProps) {
  const detail = useResource<TaskDetail>(`/api${taskPath(item.spec, item.task)}`, version);
  const entry = detail.kind === 'ready' ? evidenceEntries(detail.data).find((candidate) => candidate.id === item.id) : undefined;
  const layer = useRef<HTMLDivElement>(null);

  useEffect(() => {
    layer.current?.querySelector<HTMLElement>('[tabindex="-1"]')?.focus({ preventScroll: true });
  }, [Boolean(entry)]);

  // depois de retirar, o botão some e o foco cai no corpo: sem o visor em foco, Esc e os atalhos não chegam
  useEffect(() => {
    if (document.activeElement === document.body) layer.current?.querySelector<HTMLElement>('[tabindex="-1"]')?.focus({ preventScroll: true });
  });

  if (detail.kind === 'loading') return <LoadingState className={styles.state} label="Carregando a evidência" />;
  const onSkip = listed ? queue.onSkip : undefined;
  if (detail.kind === 'error') return <Failure onSkip={onSkip} description={detail.message} onRetry={detail.retry} />;
  if (!entry) {
    return <Failure onSkip={onSkip} title="Evidência fora da tarefa" description={`A ${item.id} não está mais na ${item.task}.`} onRetry={detail.retry} />;
  }
  return (
    <div ref={layer} className={styles.viewer}>
      <ReviewViewer
        spec={item.spec}
        task={item.task}
        taskStatus={detail.data.state.status ?? ''}
        entries={[entry]}
        current={entry}
        onNavigate={() => undefined}
        onClose={onClose}
        queue={queue}
        origin={{ taskTitle }}
        rootProps={{ tabIndex: -1, 'aria-label': entry.title }}
        archived={listed ? detail.data.archived : undefined}
        later={later}
      />
    </div>
  );
}
