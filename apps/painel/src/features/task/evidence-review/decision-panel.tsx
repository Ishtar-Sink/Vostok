import type { ReactNode } from 'react';
import { Markdown } from '../../../shared/markdown';
import type { ReviewValue } from '../../../ui';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import { ExpectedChecklist } from './expected-checklist';
import type { Marks } from './review-marks';
import marksStyles from './review-marks.module.css';
import styles from './evidence-review.module.css';

export interface ExpectedBlocksProps {
  entry: EvidenceEntry;
  marks: Marks;
  editable: boolean;
  onMark: (item: number, value: ReviewValue | null) => void;
}

export interface DecisionPanelProps extends ExpectedBlocksProps {
  /** O visor da evidência, abaixo do painel. */
  children: ReactNode;
}

/** Lista numerada, só de leitura, com o texto de cada item em Markdown. */
export function NumberedList({ items }: { items: readonly string[] }) {
  return <Markdown source={items.map((text, index) => `${index + 1}. ${text}`).join('\n')} />;
}

/** O que deve acontecer (com as marcas), o que é falha e os casos de borda. */
export function ExpectedBlocks({ entry, marks, editable, onMark }: ExpectedBlocksProps) {
  const { must = [], failsIf, edges, edgeItems = [] } = entry.notes;
  return (
    <>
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
      {edges || edgeItems.length > 0 ? (
        <section className={styles.block}>
          <h3>Casos de borda</h3>
          {edgeItems.length > 0 ? <NumberedList items={edgeItems} /> : <Markdown source={edges ?? ''} />}
        </section>
      ) : null}
    </>
  );
}

/** Coluna da direita: o que decide o aceite acima da evidência. */
export function DecisionPanel({ children, ...expected }: DecisionPanelProps) {
  return (
    <div className={marksStyles.decision}>
      <div className={marksStyles.panel}>
        <ExpectedBlocks {...expected} />
      </div>
      <div className={marksStyles.viewer}>{children}</div>
    </div>
  );
}
