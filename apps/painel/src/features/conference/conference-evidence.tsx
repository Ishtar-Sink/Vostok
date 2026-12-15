import { useEffect, useRef } from 'react';
import { useResource, type TaskDetail } from '../../shared/api';
import { ErrorState, LoadingState } from '../../ui';
import { evidenceEntries } from '../task/evidence-list/evidence-items';
import { ReviewViewer, type QueueNavigation } from '../task/evidence-review/review-viewer';
import type { QueueItem } from './conference-queue';
import styles from './conference-page.module.css';

export interface ConferenceEvidenceProps {
  item: QueueItem;
  version: number;
  queue: QueueNavigation;
  taskTitle: string;
  onClose: () => void;
}

/** A evidência atual da fila, lida da tarefa dela e aberta no mesmo visor da conferência da tarefa. */
export function ConferenceEvidence({ item, version, queue, taskTitle, onClose }: ConferenceEvidenceProps) {
  const detail = useResource<TaskDetail>(`/api/tarefas/${encodeURIComponent(item.spec)}/${encodeURIComponent(item.task)}`, version);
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
  if (detail.kind === 'error') return <ErrorState className={styles.state} description={detail.message} onRetry={detail.retry} />;
  if (!entry) {
    return <ErrorState className={styles.state} title="Evidência fora da tarefa" description={`A ${item.id} não está mais na ${item.task}.`} onRetry={detail.retry} />;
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
      />
    </div>
  );
}
