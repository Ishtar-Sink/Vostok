import type { ReactNode } from 'react';
import { navigate } from '../../shared/router';
import styles from './data-table.module.css';

export interface Column<T> {
  id: string;
  header: string;
  cell: (row: T) => ReactNode;
  /** Números e datas à direita, com algarismos de largura fixa. */
  align?: 'start' | 'end' | 'center';
  width?: string;
  /** A coluna principal ocupa o espaço livre e vira o topo do cartão no celular. */
  primary?: boolean;
  /** Coluna ordenável: o cabeçalho vira botão e o `th` leva `aria-sort`. */
  sort?: { direction: 'ascending' | 'descending' | 'none'; onToggle: () => void };
  /** Rótulo só para o leitor de tela: a coluna de ação não mostra cabeçalho. */
  hideHeader?: boolean;
}

export interface DataTableProps<T> {
  caption: string;
  columns: Column<T>[];
  rows: T[];
  rowKey: (row: T) => string;
  /** Destino da linha inteira; a linha recebe foco e abre com Enter ou espaço. */
  rowHref?: (row: T) => string;
  /** Ação da linha no clique e em Enter ou espaço; sem ela, a linha leva a `rowHref`. */
  onRowActivate?: (row: T) => void;
  /** Linha que abre e fecha: o valor vira `aria-expanded` no `tr`. */
  rowExpanded?: (row: T) => boolean | undefined;
  empty?: ReactNode;
}

const ACTIVATION_KEYS = ['Enter', ' '];

function hasSelectedText() {
  return (window.getSelection()?.toString() ?? '') !== '';
}

/** Tabela padrão: cabeçalho discreto, linha inteira clicável, coluna principal com ID e título,
 *  números à direita e, abaixo de 720 px, uma pilha de cartões com rótulo e valor. */
export function DataTable<T>({ caption, columns, rows, rowKey, rowHref, onRowActivate, rowExpanded, empty }: DataTableProps<T>) {
  if (rows.length === 0 && empty) return <>{empty}</>;
  return (
    <div className={styles.frame}>
      <table className={styles.table} role={rowExpanded ? 'treegrid' : undefined}>
        <caption className={styles.caption}>{caption}</caption>
        <colgroup>
          {columns.map((column) => (
            <col key={column.id} style={column.width ? { width: column.width } : undefined} />
          ))}
        </colgroup>
        <thead>
          <tr>
            {columns.map((column) => (
              <th key={column.id} scope="col" data-align={column.align ?? 'start'} aria-sort={column.sort?.direction}>
                {column.sort ? (
                  <button type="button" className={styles.sortButton} onClick={column.sort.onToggle}>
                    {column.header}
                    <span aria-hidden="true">{column.sort.direction === 'ascending' ? ' ▲' : column.sort.direction === 'descending' ? ' ▼' : ''}</span>
                  </button>
                ) : column.hideHeader ? (
                  <span className={styles.caption}>{column.header}</span>
                ) : (
                  column.header
                )}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => {
            const href = rowHref?.(row);
            const activate = onRowActivate ? () => onRowActivate(row) : href ? () => navigate(href) : undefined;
            return (
              <tr
                key={rowKey(row)}
                data-link={activate ? '' : undefined}
                tabIndex={activate ? 0 : undefined}
                aria-expanded={rowExpanded?.(row)}
                onClick={(event) => {
                  if (!activate || (event.target as HTMLElement).closest('a, button') || hasSelectedText()) return;
                  activate();
                }}
                onKeyDown={(event) => {
                  if (!activate || event.target !== event.currentTarget || !ACTIVATION_KEYS.includes(event.key)) return;
                  event.preventDefault();
                  activate();
                }}
              >
                {columns.map((column) => (
                  <td key={column.id} data-align={column.align ?? 'start'} data-primary={column.primary ? '' : undefined} data-label={column.header}>
                    {column.cell(row)}
                  </td>
                ))}
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

/** Célula principal: o ID em monoespaçada acima do título, com o link da linha. */
export function PrimaryCell({ id, title, href, onClick }: { id: string; title: string; href?: string; onClick?: (event: React.MouseEvent<HTMLAnchorElement>) => void }) {
  const content = (
    <>
      <span className={styles.id}>{id}</span>
      <span className={styles.title}>{title}</span>
    </>
  );
  return href ? (
    <a href={href} onClick={onClick} className={styles.primaryLink}>
      {content}
    </a>
  ) : (
    <span className={styles.primaryLink}>{content}</span>
  );
}

/** Progresso compacto: barra fina e a contagem. */
export function ProgressCell({ done, total }: { done: number; total: number }) {
  if (total === 0) return <span className={styles.muted}>—</span>;
  return (
    <span className={styles.progress} title={`${done} de ${total} concluídas`}>
      <span className={styles.track} aria-hidden="true">
        <span className={styles.fill} style={{ width: `${(done / total) * 100}%` }} />
      </span>
      <span className={styles.count}>
        {done}/{total}
      </span>
    </span>
  );
}
