import { useEffect, useId, useRef, type KeyboardEvent } from 'react';
import { useResource, type OpenSpec, type Overview } from '../../shared/api';
import { taskLabel } from '../../shared/work-address';
import { Badge, Button, Callout, Card, CheckIcon, CopyButton } from '../../ui';
import { homeSummary } from '../home/home-summary';
import { homeGroups } from '../home/pending-queues';
import { useQuestionScopes, type QuestionScope } from '../questions/questions-scopes';
import { LaterCard } from './conference-later';
import { plural, resultCounts, type Decision, type Session } from './conference-queue';
import { chatPhrases, exitLabel, laterResults, phrasesOf, rejectedSpecs, taskResults, totalText, type TaskResult } from './conference-results';
import styles from './conference-end.module.css';

export interface ConferenceEndProps {
  session: Session;
  decisions: ReadonlyMap<string, Decision>;
  skipped: ReadonlySet<string>;
  version: number;
  onReviewSkipped: () => void;
  onClose: () => void;
  /** Encerramento da lista para olhar depois. */
  later?: boolean;
  /** Mensagem do 409 que esvaziou a lista. */
  notice?: string;
  /** Specs com recusa gravada antes da releitura da lista. */
  rejectedBefore?: string[];
}

const NO_SPECS: OpenSpec[] = [];
const CHAT_HINT = 'Informe o agente no chat. Ele finaliza as tarefas aceitas e corrige as recusadas.';
const LATER_CHAT_HINT = 'Avise o agente no chat. Ele corrige o que foi recusado.';

/** O mesmo número do resumo do Início. */
function pendingTotal(specs: OpenSpec[], scopes: QuestionScope[]): number {
  const [attention, approvals] = homeGroups(specs, scopes);
  return homeSummary(attention.items, approvals.items).total;
}

function endTitle(later: boolean, empty: boolean, skipped: number): string {
  if (empty) return later ? 'Nenhum print para olhar depois' : 'Sem evidências a conferir';
  if (skipped > 0) return 'Conferência incompleta';
  return later ? 'Prints olhados' : 'Conferência concluída';
}

function SkippedNotice({ count, hint, onReview }: { count: number; hint: string; onReview: () => void }) {
  return (
    <Card tone="primary" className={styles.skipped}>
      <div>
        <p className={styles.skippedTitle}>{plural(count, 'evidência pulada', 'evidências puladas')}</p>
        <p className={styles.hint}>{hint}</p>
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
              <span className={styles.id}>{taskLabel(result.spec, result.task)}</span> <b>{result.title}</b>
              <p className={styles.hint}>{result.summary}</p>
            </div>
            <Badge tone={result.outcome.tone}>{result.outcome.label}</Badge>
          </li>
        ))}
      </ul>
    </Card>
  );
}

function NextStep({ hint, phrases }: { hint: string; phrases: string[] }) {
  return (
    <Card>
      <h3 className={styles.nextTitle}>Próximo passo</h3>
      <p className={styles.hint}>{hint}</p>
      {phrases.map((phrase) => (
        <div key={phrase} className={styles.phrase}>
          <code>{phrase}</code>
          <CopyButton text={phrase} label={`Copiar a frase “${phrase}”`} />
        </div>
      ))}
    </Card>
  );
}

function LaterOutcome({ session, decisions, skipped, rejectedBefore = [] }: Pick<ConferenceEndProps, 'session' | 'decisions' | 'skipped' | 'rejectedBefore'>) {
  const rejected = [...rejectedBefore, ...rejectedSpecs(session.items, decisions)];
  return (
    <>
      {session.items.length > 0 ? <ResultList results={laterResults(session, decisions, skipped)} /> : null}
      {rejected.length > 0 ? <NextStep hint={LATER_CHAT_HINT} phrases={phrasesOf(rejected)} /> : null}
    </>
  );
}

/** O fim da fila de `/conferir`: o total, o resultado por tarefa, a frase para o chat e a saída. */
export function ConferenceEnd(props: ConferenceEndProps) {
  const { session, decisions, skipped, version, later = false, notice } = props;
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
    if (event.key === 'Escape') props.onClose();
  }

  return (
    <div role="group" aria-labelledby={headingId} className={styles.root} onKeyDown={onKeys}>
      <div className={styles.column}>
        <span aria-hidden="true" className={styles.mark}>
          <CheckIcon size={24} />
        </span>
        <div>
          <h2 ref={heading} id={headingId} tabIndex={-1} className={styles.title}>
            {endTitle(later, empty, counts.skipped)}
          </h2>
          {empty ? null : <p className={styles.total}>{totalText(session, counts)}</p>}
        </div>
        {notice ? (
          <Callout tone="warning" live="polite">
            {notice}
          </Callout>
        ) : null}
        {counts.skipped > 0 ? (
          <SkippedNotice count={counts.skipped} hint={later ? 'Os prints pulados que ainda não foram decididos continuam na lista.' : 'As tarefas correspondentes seguem aguardando conferência.'} onReview={props.onReviewSkipped} />
        ) : null}
        {later ? <LaterOutcome {...props} /> : null}
        {!later && !empty ? (
          <>
            <ResultList results={taskResults(session, decisions, skipped, specs)} />
            <NextStep hint={CHAT_HINT} phrases={chatPhrases(session)} />
          </>
        ) : null}
        {later ? null : <LaterCard version={version} />}
        <Button className={styles.exit} onClick={props.onClose}>
          {exitLabel(pendingTotal(specs, scopes))}
        </Button>
      </div>
    </div>
  );
}
