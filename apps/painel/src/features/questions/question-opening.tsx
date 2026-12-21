import { Badge, Button, Callout, Card, EmptyState, ShortcutLegend } from '../../ui';
import type { ShortcutItem } from '../../ui/shortcut-legend/shortcut-legend.types';
import { firstOpen, orderOf, specsOf } from './questions-order';
import { allQuestions, countByKind, type QuestionKind } from './questions-rules';
import { EMPTY_TITLE, emptyText, KIND_LABEL, openingTitle, placesText } from './questions-text';
import type { Question, QuestionsDocument } from './questions-types';
import styles from './questions.module.css';

const SHORTCUTS: ShortcutItem[] = [
  { keys: ['1–5'], description: 'escolhe a opção' },
  { keys: ['0'], description: 'Outro (exige texto)' },
  { keys: ['R'], description: 'aceita a recomendação' },
  { keys: ['Ctrl', 'Enter'], description: 'próxima' },
  { keys: ['Alt', '←'], description: 'volta' },
];

const KIND_ORDER: QuestionKind[] = ['recomendada', 'outra', 'outro', 'pendente', 'bloqueada', 'nao_se_aplica', 'rever'];

/** A contagem por situação, na abertura e na revisão. */
export function QuestionCounts({ list }: { list: Question[] }) {
  const counts = countByKind(list);
  return (
    <dl className={styles.counts}>
      {KIND_ORDER.map((kind) => (
        <div key={kind}>
          <dt>{KIND_LABEL[kind]}</dt>
          <dd>{counts[kind]}</dd>
        </div>
      ))}
    </dl>
  );
}

export interface QuestionOpeningProps {
  document: QuestionsDocument;
  onStart: (id: string) => void;
  onReview: () => void;
}

export function QuestionOpening({ document, onStart, onReview }: QuestionOpeningProps) {
  const all = allQuestions(document);
  if (all.length === 0) {
    return <EmptyState className={styles.state} title={EMPTY_TITLE} description={emptyText(document.escopo)} />;
  }
  const specs = specsOf(document);
  const start = firstOpen(orderOf(document));
  return (
    <div className={styles.opening}>
      <p className={styles.eyebrow}>{`Refinamento · ${document.escopo}`}</p>
      <h1 tabIndex={-1} className={styles.heading}>{openingTitle(all.length, specs.length)}</h1>
      <ul aria-label="Specs" className={styles.specs}>
        {specs.map((spec) => (
          <li key={spec}><Badge tone="neutral">{spec}</Badge></li>
        ))}
      </ul>
      <Callout tone="info" title="Onde as respostas ficam">
        <p>{placesText(document.arquivo, document.decisoes)}</p>
      </Callout>
      <Card as="section">
        <h2 className={styles.blockTitle}>Situação das perguntas</h2>
        <QuestionCounts list={all} />
      </Card>
      <Card as="section">
        <h2 className={styles.blockTitle}>Atalhos</h2>
        <ShortcutLegend label="Atalhos" items={SHORTCUTS} layout="grid" />
        <p>Os atalhos só valem fora dos campos de texto.</p>
      </Card>
      <div className={styles.actions}>
        {start ? <Button variant="primary" onClick={() => onStart(start.id)}>{`Continuar da ${start.id}`}</Button> : null}
        <Button onClick={onReview}>Ir para a revisão</Button>
      </div>
    </div>
  );
}
