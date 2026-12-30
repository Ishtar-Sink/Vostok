import type { ReactNode } from 'react';
import { Markdown } from '../../../shared/markdown';
import type { ReviewValue } from '../../../ui';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import { ExpectedChecklist } from './expected-checklist';
import { EDGE_PREFIX, type Marks } from './review-marks';
import marksStyles from './review-marks.module.css';
import styles from './evidence-review.module.css';

export interface ExpectedBlocksProps {
  entry: EvidenceEntry;
  marks: Marks;
  editable: boolean;
  onMark: (item: string, value: ReviewValue | null) => void;
  /** Teste manual: os casos de borda em lista também recebem marca. */
  manual?: boolean;
  /** Nota de cada item do teste manual. */
  noteOf?: (item: string) => ReactNode;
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
export function ExpectedBlocks({ entry, marks, editable, onMark, manual = false, noteOf }: ExpectedBlocksProps) {
  const { must = [], failsIf, edges, edgeItems = [] } = entry.notes;
  const checks = { marks, editable, onMark, noteOf };
  const markedEdges = manual && edgeItems.length > 0;
  return (
    <>
      {must.length > 0 ? (
        <section className={styles.block}>
          <h3>Deve acontecer</h3>
          <ExpectedChecklist {...checks} items={must} />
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
          {markedEdges ? <ExpectedChecklist {...checks} items={edgeItems} label="Casos de borda" prefix={EDGE_PREFIX} /> : null}
          {!markedEdges && edgeItems.length > 0 ? <NumberedList items={edgeItems} /> : null}
          {edgeItems.length === 0 ? <Markdown source={edges ?? ''} /> : null}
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
