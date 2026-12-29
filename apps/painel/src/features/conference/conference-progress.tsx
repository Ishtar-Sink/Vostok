import { Badge, SegmentedProgress } from '../../ui';
import { decidedText, positionText, taskSegments, type Decision, type Session } from './conference-queue';
import styles from './conference-progress.module.css';

export interface ConferenceProgressProps {
  session: Session;
  index: number;
  decisions: ReadonlyMap<string, Decision>;
  /** Nome da fila, antes da posição. */
  name?: string;
}

/** Topo da fila: a posição na fila e na tarefa, as decididas e a barra por tarefa. */
export function ConferenceProgress({ session, index, decisions, name = 'Conferência' }: ConferenceProgressProps) {
  return (
    <div role="group" aria-label="Posição na fila" className={styles.progress}>
      <div className={styles.line}>
        <p className={styles.where}>
          <b className={styles.name}>{name}</b>
          <span className={styles.dot} aria-hidden="true">·</span>
          <span className={styles.position}>{positionText(session.items, index)}</span>
        </p>
        <Badge tone={decisions.size === session.items.length ? 'success' : 'neutral'} aria-live="polite">
          {decidedText(decisions, session.items.length)}
        </Badge>
      </div>
      <SegmentedProgress label="Fila por tarefa" legend="none" segments={taskSegments(session, decisions, session.items[index])} />
    </div>
  );
}
