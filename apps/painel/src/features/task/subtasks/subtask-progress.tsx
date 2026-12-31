import type { SubtaskCount } from '../../../shared/api';
import { ProgressRing } from '../../../shared/work-item/progress-ring';
import styles from './subtask-progress.module.css';

interface SubtaskProgressProps {
  count: SubtaskCount;
  blocked?: boolean;
  size?: number;
}

/** Progresso das subtarefas nas listas: o anel e "3 de 5". */
export function SubtaskProgress({ count, blocked, size }: SubtaskProgressProps) {
  const text = `${String(count.done)} de ${String(count.total)}`;
  return (
    <span className={styles.progress} title={`${text} subtarefas feitas`}>
      <ProgressRing done={count.done} total={count.total} blocked={blocked} size={size} />
      <span className={styles.progressText}>{text}</span>
    </span>
  );
}
