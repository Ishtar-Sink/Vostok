import { Badge } from '../ui/badge/badge';
import { formatDate, type LoopItem } from './api';
import { ItemCardSection } from './item-page/item-card';
import { onLinkClick } from './router';
import styles from './item-page/item-page.module.css';

function loopsLabel(total: number): string {
  return total === 1 ? '1 volta' : `${total} voltas`;
}

export function LoopsBadge({ loops }: { loops: LoopItem[] }) {
  if (loops.length === 0) return null;
  if (loops.some((item) => item.brake)) return <Badge tone="danger">{`${loopsLabel(loops.length)} · freio`}</Badge>;
  return <Badge tone="warning">{loopsLabel(loops.length)}</Badge>;
}

/** Seção das voltas detectadas, dentro do cartão da aba: uma linha neutra por volta. */
export function LoopsPanel({ loops, spec, linkTasks }: { loops: LoopItem[]; spec: string; linkTasks: boolean }) {
  if (loops.length === 0) return null;
  return (
    <ItemCardSection title="Voltas detectadas" hint={loopsLabel(loops.length)} headingId="voltas-detectadas">
      <ol aria-label="Voltas registradas" className={styles.logList}>
        {loops.map((item) => (
          <li key={`${item.number}-${item.date}`}>
            <span className={styles.logMeta}>{`#${item.number} · ${formatDate(item.date)}`}</span>
            <b>{item.signal}</b>
            <span className={styles.logLine}>
              {linkTasks && item.task ? <a href={`/tarefas/${spec}/${item.task}`} onClick={onLinkClick}>{item.target}</a> : <span>{item.target}</span>}
              <span>{`${item.count} de ${item.limit}`}</span>
              {item.brake ? <Badge tone="danger">Freio</Badge> : null}
            </span>
          </li>
        ))}
      </ol>
    </ItemCardSection>
  );
}
