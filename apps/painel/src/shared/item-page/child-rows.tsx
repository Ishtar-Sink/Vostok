import { onLinkClick } from '../router';
import { LevelChip, type LevelId } from '../work-item/level-chip';
import { ProgressRing } from '../work-item/progress-ring';
import { StatusBadge } from '../work-item/status-badge';
import styles from './item-page.module.css';

export interface ChildRow {
  level: LevelId;
  id: string;
  title: string;
  href: string;
  detail: string;
  status: string;
  progress?: { done: number; total: number };
}

/** Lista de filhos do item: chip do tipo, título, ID, selo e anel de progresso. */
export function ChildRows({ rows, label }: { rows: ChildRow[]; label: string }) {
  return (
    <ul aria-label={label} className={styles.rows}>
      {rows.map((row) => (
        <li key={row.id}>
          <a className={styles.row} href={row.href} onClick={onLinkClick}>
            <LevelChip level={row.level} />
            <span className={styles.rowText}>
              <b>{row.title}</b>
              <span>
                <span className={styles.id}>{row.id}</span>
                {row.detail ? ` · ${row.detail}` : ''}
              </span>
            </span>
            <span className={styles.rowMeta}>
              <StatusBadge status={row.status} />
              {row.progress ? <ProgressRing done={row.progress.done} total={row.progress.total} size={22} /> : null}
            </span>
          </a>
        </li>
      ))}
    </ul>
  );
}
