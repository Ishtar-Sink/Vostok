import type { ReactNode } from 'react';
import type { BadgeTone } from '../../ui/badge/badge';
import { LevelChip, type LevelId } from '../work-item/level-chip';
import { StatusBadge } from '../work-item/status-badge';
import styles from './item-page.module.css';

interface ItemHeaderProps {
  level: LevelId;
  id: string;
  status: string;
  statusLabel?: string;
  statusTone?: BadgeTone;
  title: string;
  lead?: string;
  archived?: boolean;
  children?: ReactNode;
}

export function ItemHeader({ level, id, status, statusLabel, statusTone, title, lead, archived = false, children }: ItemHeaderProps) {
  return (
    <header className={styles.header}>
      <div className={styles.headerRow}>
        <LevelChip level={level} />
        <span className={styles.id}>{id}</span>
        <StatusBadge status={status} label={statusLabel} tone={statusTone} archived={archived} />
      </div>
      <h1 tabIndex={-1} className={styles.title}>{title}</h1>
      {lead ? <p className={styles.lead}>{lead}</p> : null}
      {children}
    </header>
  );
}
