import { SegmentedProgress } from '../../ui';
import { decidedText, positionText, taskSegments, type Decision, type Session } from './conference-queue';
import styles from './conference-page.module.css';

export interface ConferenceProgressProps {
  session: Session;
  index: number;
  decisions: ReadonlyMap<string, Decision>;
}

/** Topo da fila: a posição na fila e na tarefa, as decididas e a barra por tarefa. */
export function ConferenceProgress({ session, index, decisions }: ConferenceProgressProps) {
  return (
    <div role="group" aria-label="Posição na fila" className={styles.progress}>
      <p className={styles.position}>{positionText(session.items, index)}</p>
      <p className={styles.decided}>{decidedText(decisions, session.items.length)}</p>
      <div className={styles.bar}>
        <SegmentedProgress label="Fila por tarefa" legend="none" segments={taskSegments(session, decisions, session.items[index])} />
      </div>
    </div>
  );
}
