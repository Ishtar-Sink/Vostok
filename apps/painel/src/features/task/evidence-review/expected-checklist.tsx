import { ReviewChecklist, type ReviewValue } from '../../../ui';
import type { Marks } from './review-marks';
import styles from './review-marks.module.css';

const LABEL = 'Deve acontecer';
const LABELS = { na: 'Não se aplica' };

export interface ExpectedChecklistProps {
  items: readonly string[];
  marks: Marks;
  /** Sem edição (evidência já conferida ou tarefa fechada), só a lista numerada. */
  editable: boolean;
  /** Número do item (de 1 em diante) e o valor; `null` desfaz a marca. */
  onMark: (item: number, value: ReviewValue | null) => void;
}

/** Lista do "Deve acontecer" com a marca ok, falhou ou não se aplica por item. */
export function ExpectedChecklist({ items, marks, editable, onMark }: ExpectedChecklistProps) {
  if (!editable) {
    return (
      <ol aria-label={LABEL} className={styles.plainList}>
        {items.map((text, index) => (
          <li key={index}>{`${index + 1}. ${text}`}</li>
        ))}
      </ol>
    );
  }
  return (
    <ReviewChecklist
      label={LABEL}
      labels={LABELS}
      items={items.map((text, index) => ({ id: String(index + 1), text: `${index + 1}. ${text}`, value: marks[index + 1] ?? null }))}
      onChange={(id, value) => onMark(Number(id), value)}
    />
  );
}
