import type { CSSProperties, ReactNode } from 'react';
import { onLinkClick } from '../../shared/router';
import { IconButton } from '../../ui/icon-button/icon-button';
import { ChevronDownIcon, ChevronRightIcon } from '../../ui/icons';
import { LevelChip } from '../../shared/work-item/level-chip';
import type { WorkRow } from './work-rows';
import styles from './work-frame.module.css';

/** Título que leva ao item, com as partes de apoio numa linha apagada. */
export function TitleCell({ row }: { row: WorkRow }) {
  return (
    <span className={styles.titleCell}>
      <a href={row.href} onClick={onLinkClick} className={styles.title}>{row.title}</a>
      {row.detail.length > 0 ? <span className={styles.detail}>{row.detail.map((part) => <span key={part}>{part}</span>)}</span> : null}
    </span>
  );
}

export function WorkId({ children }: { children: ReactNode }) {
  return <span className={styles.id}>{children}</span>;
}

interface ItemCellProps {
  row: WorkRow;
  open: boolean;
  onToggle: (key: string) => void;
}

/** Célula Item da árvore: seta de abrir, chip do nível e ID, recuada pela profundidade. */
export function ItemCell({ row, open, onToggle }: ItemCellProps) {
  return (
    <span className={styles.item} style={{ '--depth': row.depth } as CSSProperties}>
      {row.hasChildren ? (
        <IconButton aria-label={`${open ? 'Fechar' : 'Abrir'} os filhos de ${row.id}`} aria-expanded={open} icon={open ? <ChevronDownIcon /> : <ChevronRightIcon />} onClick={() => onToggle(row.key)} />
      ) : (
        <span className={styles.twistSpace} />
      )}
      <LevelChip level={row.level} />
      <WorkId>{row.id}</WorkId>
    </span>
  );
}

/** Envolve a tabela do Trabalho: cabeçalho em caixa normal e linhas compactas, como no protótipo. */
export function WorkTable({ children }: { children: ReactNode }) {
  return <div className={styles.tableWrap}>{children}</div>;
}

/** Pai do item: a spec, para a tarefa, ou o projeto; sem pai, um traço. */
export function ParentLink({ row }: { row: WorkRow }) {
  if (!row.parent) return <>—</>;
  const href = row.level === 'task' ? `/specs/${row.parent}` : `/projetos/${row.parent}`;
  return <a href={href} onClick={onLinkClick} className={styles.parentLink}>{row.parent}</a>;
}
