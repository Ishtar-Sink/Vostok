import { useState } from 'react';
import { onLinkClick } from '../../shared/router';
import { LevelChip } from '../../shared/work-item/level-chip';
import { ProgressRing } from '../../shared/work-item/progress-ring';
import { StatusBadge } from '../../shared/work-item/status-badge';
import { CardLink } from '../../ui/card-link/card-link';
import { DataTable } from '../../ui/data-table/data-table';
import { ItemCell, ParentLink, TitleCell, WorkId, WorkTable } from './work-frame';
import styles from './work-views.module.css';
import type { Work, WorkRow } from './work-rows';

const startsOpen = (row: WorkRow, expandSpecs: boolean) => row.level === 'project' || (row.level === 'spec' && expandSpecs);

export function WorkTree({ work, expandSpecs }: { work: Work; expandSpecs: boolean }) {
  const [flipped, setFlipped] = useState<Set<string>>(new Set());
  const isOpen = (row: WorkRow) => flipped.has(row.key) !== startsOpen(row, expandSpecs);
  const toggle = (key: string) => {
    setFlipped((current) => {
      const next = new Set(current);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  };
  const walk = (row: WorkRow): WorkRow[] => [row, ...(isOpen(row) ? work.childrenOf(row.key).flatMap(walk) : [])];
  return (
    <WorkTable>
      <DataTable
        caption="Árvore do trabalho"
        rows={work.roots.flatMap(walk)}
        rowKey={(row) => row.key}
        rowHref={(row) => row.href}
        columns={[
          { id: 'item', header: 'Item', primary: true, width: '260px', cell: (row) => <ItemCell row={row} open={isOpen(row)} onToggle={toggle} /> },
          { id: 'title', header: 'Título', cell: (row) => <TitleCell row={row} /> },
          { id: 'status', header: 'Status', width: '190px', cell: (row) => <StatusBadge status={row.status} label={row.statusLabel} tone={row.tone} /> },
          { id: 'progress', header: 'Progresso', width: '120px', cell: (row) => <ProgressRing done={row.done} total={row.total} blocked={row.status === 'blocked'} /> },
        ]}
      />
    </WorkTable>
  );
}

export function WorkList({ work }: { work: Work }) {
  return (
    <WorkTable>
      <DataTable
        caption="Lista do trabalho"
        rows={work.list}
        rowKey={(row) => row.key}
        rowHref={(row) => row.href}
        columns={[
          { id: 'level', header: 'Nível', width: '130px', primary: true, cell: (row) => <LevelChip level={row.level} /> },
          { id: 'id', header: 'ID', width: '120px', cell: (row) => <WorkId>{row.id}</WorkId> },
          { id: 'title', header: 'Título', cell: (row) => <TitleCell row={row} /> },
          { id: 'parent', header: 'Pai', width: '110px', cell: (row) => <ParentLink row={row} /> },
          { id: 'progress', header: 'Progresso', width: '120px', cell: (row) => <ProgressRing done={row.done} total={row.total} /> },
          { id: 'status', header: 'Status', width: '190px', cell: (row) => <StatusBadge status={row.status} label={row.statusLabel} tone={row.tone} /> },
        ]}
      />
    </WorkTable>
  );
}

export function WorkCards({ work }: { work: Work }) {
  return (
    <ul className={styles.cards} aria-label="Quadro do trabalho">
      {work.list.map((row) => (
        <li key={row.key}>
          <CardLink href={row.href} onClick={onLinkClick} className={styles.card}>
            <span className={styles.cardTop}>
              <LevelChip level={row.level} />
              <WorkId>{row.id}</WorkId>
              <StatusBadge status={row.status} label={row.statusLabel} tone={row.tone} />
            </span>
            <span className={styles.cardTitle}>{row.title}</span>
          </CardLink>
        </li>
      ))}
    </ul>
  );
}
