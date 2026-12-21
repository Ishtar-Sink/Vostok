import { useEffect, useId, useRef, type KeyboardEvent } from 'react';
import { useResource, type OpenSpec, type Overview } from '../../shared/api';
import { Badge, Button, Card, CheckIcon, CopyButton } from '../../ui';
import { homeSummary } from '../home/home-summary';
import { homeGroups } from '../home/pending-queues';
import { useQuestionScopes, type QuestionScope } from '../questions/questions-scopes';
import { plural, resultCounts, type Decision, type Session } from './conference-queue';
import { chatPhrases, exitLabel, taskResults, totalText, type TaskResult } from './conference-results';
import styles from './conference-end.module.css';

export interface ConferenceEndProps {
  session: Session;
  decisions: ReadonlyMap<string, Decision>;
  skipped: ReadonlySet<string>;
  version: number;
  onReviewSkipped: () => void;
  onClose: () => void;
}

const NO_SPECS: OpenSpec[] = [];

/** O mesmo número do resumo do Início. */
function pendingTotal(specs: OpenSpec[], scopes: QuestionScope[]): number {
  const [attention, approvals] = homeGroups(specs, scopes);
  return homeSummary(attention.items, approvals.items).total;
}

function endTitle(empty: boolean, skipped: number): string {
  if (empty) return 'Sem evidências a conferir';
  return skipped > 0 ? 'Conferência incompleta' : 'Conferência concluída';
}

function SkippedNotice({ count, onReview }: { count: number; onReview: () => void }) {
  return (
    <Card tone="primary" className={styles.skipped}>
      <div>
        <p className={styles.skippedTitle}>{plural(count, 'evidência pulada', 'evidências puladas')}</p>
        <p className={styles.hint}>As tarefas correspondentes seguem aguardando conferência.</p>
      </div>
      <Button variant="primary" onClick={onReview}>
        Conferir puladas
      </Button>
    </Card>
  );
}

function ResultList({ results }: { results: TaskResult[] }) {
  return (
    <Card className={styles.results}>
      <ul aria-label="Resultado por tarefa" className={styles.list}>
        {results.map((result) => (
          <li key={`${result.spec}/${result.task}`} className={styles.result}>
            <div className={styles.resultText}>
              <span className={styles.id}>{`${result.spec} · ${result.task}`}</span> <b>{result.title}</b>
              <p className={styles.hint}>{result.summary}</p>
            </div>
            <Badge tone={result.outcome.tone}>{result.outcome.label}</Badge>
          </li>
        ))}
      </ul>
    </Card>
  );
}

function NextStep({ phrases }: { phrases: string[] }) {
  return (
    <Card>
      <h3 className={styles.nextTitle}>Próximo passo</h3>
      <p className={styles.hint}>Informe o agente no chat. Ele finaliza as tarefas aceitas e corrige as recusadas.</p>
      {phrases.map((phrase) => (
        <div key={phrase} className={styles.phrase}>
          <code>{phrase}</code>
          <CopyButton text={phrase} label={`Copiar a frase “${phrase}”`} />
        </div>
      ))}
    </Card>
  );
}

/** O fim da fila de `/conferir`: o total, o resultado por tarefa, a frase para o chat e a saída. */
export function ConferenceEnd({ session, decisions, skipped, version, onReviewSkipped, onClose }: ConferenceEndProps) {
  const overview = useResource<Overview>('/api/visao', version);
  const specs = overview.kind === 'ready' ? overview.data.specs : NO_SPECS;
  const scopes = useQuestionScopes(version);
  const heading = useRef<HTMLHeadingElement>(null);
  const headingId = useId();
  const counts = resultCounts(session.items, decisions, skipped);
  const empty = session.items.length === 0;

  // o visor sai da tela com o foco dentro: sem o foco no título, o Esc e o leitor de tela caem no corpo da página
  useEffect(() => heading.current?.focus(), []);

  function onKeys(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === 'Escape') onClose();
  }

  return (
    <div role="group" aria-labelledby={headingId} className={styles.root} onKeyDown={onKeys}>
      <div className={styles.column}>
        <span aria-hidden="true" className={styles.mark}>
          <CheckIcon size={24} />
        </span>
        <div>
          <h2 ref={heading} id={headingId} tabIndex={-1} className={styles.title}>
            {endTitle(empty, counts.skipped)}
          </h2>
          {empty ? null : <p className={styles.total}>{totalText(session, counts)}</p>}
        </div>
        {counts.skipped > 0 ? <SkippedNotice count={counts.skipped} onReview={onReviewSkipped} /> : null}
        {empty ? null : (
          <>
            <ResultList results={taskResults(session, decisions, skipped, specs)} />
            <NextStep phrases={chatPhrases(session)} />
          </>
        )}
        <Button className={styles.exit} onClick={onClose}>
          {exitLabel(pendingTotal(specs, scopes))}
        </Button>
      </div>
    </div>
  );
}
