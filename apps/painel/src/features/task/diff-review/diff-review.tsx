import { Fragment } from 'react';
import { formatDate, type DiffFinding, type DiffReviewData } from '../../../shared/api';
import { Badge, type BadgeTone } from '../../../ui/badge/badge';
import { DataTable, type Column } from '../../../ui/data-table/data-table';
import { noteParts } from '../task-diff/task-diff';
import styles from './diff-review.module.css';

const KNOWN_SEVERITIES = ['bloqueia', 'recomenda', 'observa'];
const SEVERITY_TONES: Record<string, BadgeTone> = { bloqueia: 'danger', recomenda: 'warning', observa: 'neutral' };
const tone = (severity: string): BadgeTone => SEVERITY_TONES[severity] ?? 'neutral';

function severityCounts(findings: DiffFinding[]): [string, number][] {
  const counts = new Map<string, number>();
  for (const finding of findings) counts.set(finding.severity, (counts.get(finding.severity) ?? 0) + 1);
  const unknown = [...counts.keys()].filter((severity) => !KNOWN_SEVERITIES.includes(severity));
  return [...KNOWN_SEVERITIES, ...unknown].filter((severity) => counts.has(severity)).map((severity) => [severity, counts.get(severity)!]);
}

function Note({ text }: { text: string }) {
  return (
    <>
      {noteParts(text).map((part, index) => (part.code ? <code key={index}>{part.text}</code> : <Fragment key={index}>{part.text}</Fragment>))}
    </>
  );
}

const COLUMNS: Column<DiffFinding>[] = [
  { id: 'number', header: '#', align: 'end', cell: (finding) => finding.number },
  { id: 'severity', header: 'Severidade', cell: (finding) => <Badge tone={tone(finding.severity)}>{finding.severity}</Badge> },
  { id: 'location', header: 'Onde', cell: (finding) => <code className={styles.location}>{finding.location.replace(/^`|`$/g, '')}</code> },
  { id: 'problem', header: 'Problema', primary: true, cell: (finding) => <Note text={finding.problem} /> },
  { id: 'suggestion', header: 'Sugestão', cell: (finding) => <Note text={finding.suggestion} /> },
  {
    id: 'decision',
    header: 'Decisão',
    cell: (finding) => {
      if (finding.decision) return finding.decision;
      if (finding.severity === 'bloqueia') return <Badge tone="warning">Aguarda decisão</Badge>;
      return <span className={styles.muted}>—</span>;
    },
  },
];

/** Achados das personas sobre a diff da tarefa, só de leitura: a decisão é do usuário (SPEC-081, DEC-005). */
export function DiffReview({ reviews, headingId = 'revisao-da-diff' }: { reviews: DiffReviewData[]; headingId?: string }) {
  if (reviews.length === 0) return null;
  return (
    <section aria-labelledby={headingId} className={styles.root}>
      <h2 id={headingId}>Revisão da diff</h2>
      <p className={styles.intro}>Achados das personas especialistas sobre o código desta tarefa. A decisão sobre um achado que bloqueia é do usuário.</p>
      {reviews.map((review) => {
        const titleId = `${headingId}-${review.persona}`;
        return (
          <article key={review.persona} aria-labelledby={titleId} className={styles.persona}>
            <h3 id={titleId} className={styles.personaTitle}>{review.persona}</h3>
            <p className={styles.meta}>Rodada {review.round} · {formatDate(review.date)}</p>
            <div className={styles.counts}>
              {severityCounts(review.findings).map(([severity, count]) => (
                <Badge key={severity} tone={tone(severity)}>{`${count} ${severity}`}</Badge>
              ))}
            </div>
            {review.findings.length === 0 ? (
              <p>Nenhum achado.</p>
            ) : (
              <DataTable caption={`Achados de ${review.persona}`} columns={COLUMNS} rows={review.findings} rowKey={(finding) => finding.number} />
            )}
          </article>
        );
      })}
    </section>
  );
}
