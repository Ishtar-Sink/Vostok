import type { ReactNode } from 'react';
import { formatDateTime } from '../../../shared/api';
import { Markdown } from '../../../shared/markdown';
import { Badge } from '../../../ui/badge/badge';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import { logFactsOf } from './log-facts';
import marksStyles from './review-marks.module.css';
import styles from './evidence-review.module.css';

export interface RichSideProps {
  entry: EvidenceEntry;
  /** Texto do log lido; null enquanto não está disponível. */
  log: string | null;
}

/** IDs de `Cobre`, separados por vírgula. */
export function coversOf(covers: string | undefined): string[] {
  return (covers ?? '').split(',').map((id) => id.trim()).filter(Boolean);
}

function DoneFacts({ entry, log }: RichSideProps) {
  const facts = logFactsOf(log);
  const command = entry.review?.command?.trim();
  const rows: [string, ReactNode][] = [];
  if (command) rows.push(['Comando', <code key="command">{command}</code>]);
  if (facts.date) rows.push(['Data', formatDateTime(facts.date)]);
  if (facts.commit) rows.push(['Commit', <code key="commit">{facts.commit}</code>]);
  if (facts.exitCode !== null) rows.push(['Código de saída', facts.exitCode]);
  if (rows.length === 0) return null;
  return (
    <dl className={marksStyles.facts}>
      {rows.map(([term, value]) => (
        <div key={term} className={marksStyles.fact}>
          <dt>{term}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** Coluna da esquerda da conferência: o objetivo, os IDs cobertos e o que o agente fez. */
export function RichSide({ entry, log }: RichSideProps) {
  const { objective, done, covers } = entry.notes;
  const ids = coversOf(covers);
  const facts = <DoneFacts entry={entry} log={log} />;
  return (
    <>
      {objective ? (
        <section className={styles.block}>
          <h3>Objetivo</h3>
          <Markdown source={objective} />
        </section>
      ) : null}
      {ids.length > 0 ? (
        <section className={styles.block}>
          <h3>Cobre</h3>
          <ul className={marksStyles.coverList}>
            {ids.map((id) => (
              <li key={id}>
                <Badge tone="neutral">{id}</Badge>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
      <section className={styles.block}>
        <h3>O que foi feito</h3>
        {done ? <Markdown source={done} /> : null}
        {facts}
      </section>
    </>
  );
}
