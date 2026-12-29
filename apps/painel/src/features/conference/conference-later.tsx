import { useId } from 'react';
import { useConferenceQueue, type ConferenceTask } from '../../shared/review-queue-api';
import { navigate, onLinkClick } from '../../shared/router';
import { conferenceHref, taskLabel } from '../../shared/work-address';
import { Badge, Button, Card, ErrorState } from '../../ui';
import linkStyles from '../task/evidence-review/evidence-review.module.css';
import { plural } from './conference-queue';
import styles from './conference-end.module.css';

export function LaterError({ message, onRetry }: { message: string; onRetry: () => void }) {
  return <ErrorState title="Não foi possível ler os prints para olhar depois" description={message} onRetry={onRetry} />;
}

function LaterRow({ task }: { task: ConferenceTask }) {
  return (
    <li className={styles.result}>
      {/* a cor, o foco e o sublinhado do link da tarefa no visor, para não cair no azul do navegador */}
      <div className={`${linkStyles.origin} ${styles.resultText}`}>
        <a href={conferenceHref({ later: true, spec: task.spec, task: task.task })} onClick={onLinkClick}>
          <span className={styles.id}>{taskLabel(task.spec, task.task)}</span> <b>{task.task_title}</b>{' '}
          <span className={styles.hint}>{`· ${plural(task.evidences.length, 'print', 'prints')}`}</span>
        </a>
      </div>
    </li>
  );
}

/** O grupo no fim da fila de `/conferir`: os prints que a máquina aprovou e ninguém olhou. */
export function LaterCard({ version }: { version: number }) {
  const queue = useConferenceQueue(version, true);
  const headingId = useId();
  if (queue.kind === 'loading') return null;
  if (queue.kind === 'error') return <LaterError message={queue.message} onRetry={queue.retry} />;
  const tasks = queue.data.tasks ?? [];
  if (tasks.length === 0) return null;
  const total = tasks.reduce((sum, task) => sum + task.evidences.length, 0);
  return (
    <Card as="section" aria-labelledby={headingId} className={styles.results}>
      <div className={styles.result}>
        <div className={styles.resultText}>
          <h3 id={headingId} className={styles.nextTitle}>Para olhar depois</h3>
          <p className={styles.hint}>Prints aprovados pela máquina. Não bloqueiam nada.</p>
        </div>
        <Badge tone="info">{total}</Badge>
      </div>
      <ul className={styles.list}>
        {tasks.map((task) => (
          <LaterRow key={`${task.spec}/${task.task}`} task={task} />
        ))}
      </ul>
      <div className={styles.result}>
        <Button onClick={() => navigate(conferenceHref({ later: true }))}>Olhar agora</Button>
      </div>
    </Card>
  );
}
