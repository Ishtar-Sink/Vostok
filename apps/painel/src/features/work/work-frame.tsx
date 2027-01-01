import type { CSSProperties, ReactNode } from 'react';
import { onLinkClick } from '../../shared/router';
import { IconButton } from '../../ui/icon-button/icon-button';
import { ChevronDownIcon, ChevronRightIcon } from '../../ui/icons';
import { LevelChip } from '../../shared/work-item/level-chip';
import type { ActionTone, TaskAction } from '../../shared/attention';
import type { WorkRow } from './work-rows';
import styles from './work-frame.module.css';

export function WorkId({ children }: { children: ReactNode }) {
  return <span className={styles.id}>{children}</span>;
}

interface ItemCellProps {
  row: WorkRow;
  open?: boolean;
  onToggle?: (key: string) => void;
  withParent?: boolean;
}

/** Texto colorido pelo tom da ação ou da pendência: vermelho, roxo ou apagado. */
export function ToneText({ tone, children }: { tone: ActionTone; children: ReactNode }) {
  return <span className={styles[tone]}>{children}</span>;
}

/** A ação da tarefa: na tabela, o texto de `action.text`; no cartão, o de `action.cardText`, e nada quando é `null`. */
export function ActionText({ action, place }: { action: TaskAction; place: 'table' | 'card' }) {
  const text = place === 'table' ? action.text : action.cardText;
  return text === null ? null : <ToneText tone={action.tone}>{text}</ToneText>;
}

/** Célula Item: seta no projeto, na onda e na tarefa com subtarefas, chip do nível, ID e título juntos (sem link), recuados pela profundidade; o pai e os detalhes vão na linha de apoio. */
export function ItemCell({ row, open = false, onToggle, withParent = false }: ItemCellProps) {
  return (
    <span className={styles.item} data-level={row.level} style={{ '--depth': row.depth } as CSSProperties}>
      {onToggle ? (
        (row.level === 'project' || row.level === 'wave' || row.level === 'task') && row.hasChildren ? (
          <IconButton aria-label={`${open ? 'Fechar' : 'Abrir'} ${row.level === 'task' ? 'as subtarefas' : 'os filhos'} de ${row.id}`} aria-expanded={open} icon={open ? <ChevronDownIcon /> : <ChevronRightIcon />} onClick={() => onToggle(row.key)} />
        ) : (
          <span className={row.level === 'task' || row.level === 'subtask' ? styles.leafSpace : styles.twistSpace} />
        )
      ) : null}
      {row.group || row.level === 'wave' ? null : <LevelChip level={row.level} />}
      <span className={styles.titleCell}>
        <span className={styles.itemTop}>
          {row.group || row.level === 'wave' ? null : <WorkId>{row.id}</WorkId>}
          <span className={styles.title}>{row.title}</span>
        </span>
        {withParent || row.detail.length > 0 ? (
          <span className={styles.detail}>
            {withParent && row.parent ? <ParentLink row={row} /> : null}
            {row.detail.map((part) => <span key={part}>{part}</span>)}
          </span>
        ) : null}
      </span>
    </span>
  );
}

/** Envolve a tabela do Trabalho: cabeçalho em caixa normal e linhas compactas, como no protótipo. Com `tight`, as células têm menos espaço dos lados, para a tabela de sete colunas. */
export function WorkTable({ children, tight = false }: { children: ReactNode; tight?: boolean }) {
  return <div className={tight ? `${styles.tableWrap} ${styles.tight}` : styles.tableWrap}>{children}</div>;
}

/** Última coluna das tabelas do Trabalho: o "Abrir" com a altura da linha, que vira faixa no celular. */
export function OpenLink({ row }: { row: WorkRow }) {
  return (
    <a href={row.href} onClick={onLinkClick} className={styles.open} aria-label={`Abrir ${row.id}`}>
      <span className={styles.openText}>Abrir</span>
      <ChevronRightIcon />
    </a>
  );
}

/** Pai do item: a spec, para a história e a tarefa, ou o projeto; sem pai, um traço. */
export function ParentLink({ row }: { row: WorkRow }) {
  if (!row.parent) return <>—</>;
  const href = row.level === 'spec' ? `/projetos/${row.parent}` : `/specs/${row.parent}`;
  return <a href={href} onClick={onLinkClick} className={styles.parentLink}>{row.parent}</a>;
}
