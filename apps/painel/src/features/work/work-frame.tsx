import { useState, type CSSProperties, type ReactNode } from 'react';
import { onLinkClick } from '../../shared/router';
import { Button } from '../../ui/button/button';
import { Callout } from '../../ui/callout/callout';
import { IconButton } from '../../ui/icon-button/icon-button';
import { ChevronDownIcon, ChevronRightIcon, LayersIcon, ListIcon, PlusIcon } from '../../ui/icons';
import { PageHeader } from '../../ui/page-header/page-header';
import { LevelChip } from '../../shared/work-item/level-chip';
import { Columns2Icon } from './work-icons';
import type { WorkRow, WorkState } from './work-rows';
import styles from './work-frame.module.css';

export type WorkView = 'arvore' | 'lista' | 'quadro';

const VIEWS = [
  { id: 'arvore', label: 'Árvore', href: '/projetos', Icon: LayersIcon },
  { id: 'lista', label: 'Lista', href: '/specs', Icon: ListIcon },
  { id: 'quadro', label: 'Quadro', href: '/tarefas', Icon: Columns2Icon },
] as const;

const STATE_LABELS: Record<WorkState, string> = { ativas: 'Ativas', arquivadas: 'Arquivadas', canceladas: 'Canceladas', todas: 'Todas' };
const NEW_TASK_PHRASE = 'crie uma tarefa para …';

interface WorkFrameProps {
  view: WorkView;
  state: WorkState;
  onStateChange: (state: WorkState) => void;
  states?: WorkState[];
  counts?: Partial<Record<WorkState, number>>;
  children: ReactNode;
}

/** Moldura da tela Trabalho: título, botão principal, troca de vista e estado, comuns às três vistas. */
export function WorkFrame({ view, state, onStateChange, states = ['ativas', 'arquivadas', 'todas'], counts, children }: WorkFrameProps) {
  const [copied, setCopied] = useState(false);
  const copy = () => {
    void navigator.clipboard.writeText(NEW_TASK_PHRASE).then(() => setCopied(true));
  };
  return (
    <>
      <PageHeader title="Trabalho" subtitle="A hierarquia inteira numa árvore só: projeto › spec › tarefa." actions={<Button variant="primary" icon={<PlusIcon />} onClick={copy}>Nova tarefa</Button>} />
      {copied ? <Callout tone="info" live="polite">Frase copiada: cole no chat do agente.</Callout> : null}
      <div className={styles.bar}>
        <nav aria-label="Visão" className={styles.seg}>
          {VIEWS.map(({ id, label, href, Icon }) => (
            <a key={id} href={href} onClick={onLinkClick} aria-current={view === id ? 'page' : undefined}>
              <Icon size={16} />
              {label}
            </a>
          ))}
        </nav>
        <div role="group" aria-label="Estado" className={styles.chips}>
          {states.map((value) => (
            <Button key={value} variant="ghost" className={styles.chip} aria-pressed={state === value} onClick={() => onStateChange(value)}>
              {counts?.[value] === undefined ? STATE_LABELS[value] : `${STATE_LABELS[value]} (${String(counts[value])})`}
            </Button>
          ))}
        </div>
      </div>
      {children}
    </>
  );
}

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
