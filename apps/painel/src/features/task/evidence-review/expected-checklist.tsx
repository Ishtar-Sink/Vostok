import type { ReactNode } from 'react';
import { Markdown } from '../../../shared/markdown';
import { ReviewChecklist, type ReviewValue } from '../../../ui';
import type { Marks } from './review-marks';
import styles from './review-marks.module.css';

const LABELS = { na: 'Não se aplica' };

export interface ExpectedChecklistProps {
  items: readonly string[];
  marks: Marks;
  /** Sem edição (evidência já conferida ou tarefa fechada), só a lista numerada. */
  editable: boolean;
  /** Código do item, como `3` ou `B1`, e o valor; `null` desfaz a marca. */
  onMark: (item: string, value: ReviewValue | null) => void;
  /** Nome da lista para o leitor de tela. */
  label?: string;
  /** Letra antes do número do item. */
  prefix?: string;
  /** Nota de cada item, no teste manual; com ela, o item também pode ficar bloqueado. */
  noteOf?: (item: string) => ReactNode;
}

/** Lista de itens a conferir, com a marca de cada um. */
export function ExpectedChecklist({ items, marks, editable, onMark, label = 'Deve acontecer', prefix = '', noteOf }: ExpectedChecklistProps) {
  const rows = items.map((text, index) => {
    const id = `${prefix}${index + 1}`;
    return { id, text: <Markdown source={`${id}. ${text}`} inline /> };
  });
  if (!editable) {
    return (
      <ol aria-label={label} className={styles.plainList}>
        {rows.map((row) => (
          <li key={row.id}>{row.text}</li>
        ))}
      </ol>
    );
  }
  return (
    <ReviewChecklist
      label={label}
      labels={LABELS}
      blockable={Boolean(noteOf)}
      items={rows.map((row) => ({ ...row, value: marks[row.id] ?? null, extra: noteOf?.(row.id) }))}
      onChange={onMark}
    />
  );
}
