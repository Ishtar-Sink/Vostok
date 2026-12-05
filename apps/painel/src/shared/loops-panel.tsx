import { Badge } from '../ui/badge/badge';
import { formatDate, type LoopItem } from './api';
import { onLinkClick } from './router';
import page from './page.module.css';
import styles from './loops-panel.module.css';

function loopsLabel(total: number): string {
  return total === 1 ? '1 volta' : `${total} voltas`;
}

export function LoopsBadge({ loops }: { loops: LoopItem[] }) {
  if (loops.length === 0) return null;
  if (loops.some((item) => item.brake)) return <Badge tone="danger">{`${loopsLabel(loops.length)} · freio`}</Badge>;
  return <Badge tone="warning">{loopsLabel(loops.length)}</Badge>;
}

export function LoopsPanel({ loops, spec, linkTasks }: { loops: LoopItem[]; spec: string; linkTasks: boolean }) {
  if (loops.length === 0) return null;
  return (
    <section aria-labelledby="voltas-detectadas">
      <p id="voltas-detectadas" className={page.asideTitle}>Voltas detectadas</p>
      <ol aria-label="Voltas registradas" className={styles.list}>
        {loops.map((item) => (
          <li key={`${item.number}-${item.date}`}>
            <span className={styles.meta}>{`#${item.number} · ${formatDate(item.date)}`}</span>
            <span className={styles.signal}>{item.signal}</span>
            <span className={styles.line}>
              {linkTasks && item.task ? <a href={`/tarefas/${spec}/${item.task}`} onClick={onLinkClick}>{item.target}</a> : <span>{item.target}</span>}
              <span className={styles.count}>{`${item.count} de ${item.limit}`}</span>
              {item.brake ? <Badge tone="danger">Freio</Badge> : null}
            </span>
          </li>
        ))}
      </ol>
    </section>
  );
}
