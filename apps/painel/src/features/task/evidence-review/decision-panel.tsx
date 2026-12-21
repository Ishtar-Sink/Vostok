import type { ReactNode } from 'react';
import { Markdown } from '../../../shared/markdown';
import type { ReviewValue } from '../../../ui';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import { ExpectedChecklist } from './expected-checklist';
import type { Marks } from './review-marks';
import marksStyles from './review-marks.module.css';
import styles from './evidence-review.module.css';

export interface DecisionPanelProps {
  entry: EvidenceEntry;
  marks: Marks;
  editable: boolean;
  onMark: (item: number, value: ReviewValue | null) => void;
  /** O visor da evidência, abaixo do painel. */
  children: ReactNode;
}

/** Coluna da direita: o que deve acontecer (com as marcas), o que é falha e os casos de borda, acima da evidência. */
export function DecisionPanel({ entry, marks, editable, onMark, children }: DecisionPanelProps) {
  const { must = [], failsIf, edges } = entry.notes;
  return (
    <div className={marksStyles.decision}>
      <div className={marksStyles.panel}>
        {must.length > 0 ? (
          <section className={styles.block}>
            <h3>Deve acontecer</h3>
            <ExpectedChecklist items={must} marks={marks} editable={editable} onMark={onMark} />
          </section>
        ) : null}
        {failsIf ? (
          <section className={styles.block}>
            <h3>É falha se</h3>
            <Markdown source={failsIf} />
          </section>
        ) : null}
        {edges ? (
          <section className={styles.block}>
            <h3>Casos de borda</h3>
            <Markdown source={edges} />
          </section>
        ) : null}
      </div>
      <div className={marksStyles.viewer}>{children}</div>
    </div>
  );
}
