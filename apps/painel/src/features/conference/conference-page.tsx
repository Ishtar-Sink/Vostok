import { useEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import { useConferenceQueue } from '../../shared/review-queue-api';
import { navigate } from '../../shared/router';
import { conferenceHref, taskLabel, type ConferenceEntry } from '../../shared/work-address';
import { ErrorState, LoadingState } from '../../ui';
import type { DecisionAction } from '../task/evidence-review/review-ask';
import type { LaterReview } from '../task/evidence-review/review-viewer';
import frameStyles from '../task/evidence-review/review-frame.module.css';
import { ConferenceEnd } from './conference-end';
import { ConferenceEvidence } from './conference-evidence';
import { ConferenceProgress } from './conference-progress';
import { rejectedSpecs } from './conference-results';
import { handoffText, itemKey, nextUndecided, sameTask, sessionOf, settledKeys, skipToEnd, verdictOf, type Decision, type QueueItem, type Session } from './conference-queue';
import { HandoffToast } from './handoff-toast';
import styles from './conference-page.module.css';

const DECISIONS: Record<DecisionAction, Decision> = { aceitar: 'aceita', recusar: 'recusada', bloquear: 'bloqueada' };

export interface ConferencePageProps {
  entry: ConferenceEntry;
  version: number;
}

interface ConferenceJourneyProps {
  session: Session;
  version: number;
  onClose: () => void;
  later?: boolean;
  notice?: string;
  visit: number;
  rejectedBefore?: string[];
  onStale: (message: string, item: QueueItem, rejected: string[]) => void;
}

interface LaterSource {
  session: Session;
  item: QueueItem;
  visit: number;
  notice?: string;
  onStale: (message: string) => void;
}

function laterReviewOf({ session, item, ...rest }: LaterSource): LaterReview {
  return { ...rest, verdict: verdictOf(session, item) };
}

function ConferenceJourney({ session, version, onClose, later, visit, rejectedBefore, onStale, ...props }: ConferenceJourneyProps) {
  const [notice, setNotice] = useState(props.notice);
  const [withdrawnKeys, setWithdrawnKeys] = useState<ReadonlySet<string>>(new Set());
  const [index, setIndex] = useState(session.start);
  const [decisions, setDecisions] = useState<ReadonlyMap<string, Decision>>(new Map());
  const [handoff, setHandoff] = useState<string | null>(null);
  const [items, setItems] = useState(session.items);
  const [skipped, setSkipped] = useState<ReadonlySet<string>>(new Set());
  const [ended, setEnded] = useState(session.items.length === 0);
  const live: Session = { ...session, items };
  const current = items[index];
  const taskTitle = (current && session.tasks.find((task) => sameTask(current, task))?.task_title) || '';

  function go(target: number) {
    setNotice(undefined);
    setHandoff(null);
    setIndex(target);
  }

  function follow(target: number, order: QueueItem[], results: ReadonlyMap<string, Decision>, marked: ReadonlySet<string>) {
    const following = order[target];
    setNotice(undefined);
    setHandoff(sameTask(following, current) ? null : handoffText({ ...session, items: order }, results, current, following, marked));
    setItems(order);
    setIndex(target);
  }

  function decided(action: DecisionAction) {
    setNotice(undefined);
    const updated = new Map(decisions).set(itemKey(current), DECISIONS[action]);
    setDecisions(updated);
    const target = nextUndecided(items, index, settledKeys(updated, skipped));
    if (target === null) setEnded(true);
    else follow(target, items, updated, skipped);
  }

  function skip() {
    setNotice(undefined);
    const marked = new Set(skipped).add(itemKey(current));
    setSkipped(marked);
    const moved = skipToEnd(items, index, settledKeys(decisions, marked));
    if (moved) follow(moved.index, moved.items, decisions, marked);
    else setEnded(true);
  }

  function reviewSkipped() {
    setNotice(undefined);
    setHandoff(null);
    setItems(session.items);
    setIndex(session.items.findIndex((item) => !decisions.has(itemKey(item))));
    setSkipped(new Set());
    setEnded(false);
  }

  function withdrawn() {
    const rest = new Map(decisions);
    rest.delete(itemKey(current));
    setDecisions(rest);
    setWithdrawnKeys(new Set(withdrawnKeys).add(itemKey(current)));
  }

  if (ended) {
    const ending = { session, decisions, skipped, version, later, notice, rejectedBefore };
    return <ConferenceEnd {...ending} onReviewSkipped={reviewSkipped} onClose={onClose} />;
  }

  const queue = {
    position: `${index + 1} de ${items.length}`,
    onPrevious: index > 0 ? () => go(index - 1) : undefined,
    onNext: index < items.length - 1 ? () => go(index + 1) : undefined,
    onDecided: decided,
    onSkip: skip,
    onWithdrawn: withdrawn,
  };
  const stale = (message: string) => onStale(message, current, rejectedSpecs(items, decisions));
  // o item com a decisão retirada já saiu da lista: volta a se comportar como qualquer evidência a conferir
  const review = later && !withdrawnKeys.has(itemKey(current)) ? laterReviewOf({ session: live, item: current, visit, notice, onStale: stale }) : undefined;

  return (
    <>
      <ConferenceProgress session={live} index={index} decisions={decisions} name={later ? 'Para olhar depois' : undefined} />
      <ConferenceEvidence key={itemKey(current)} item={current} version={version} onClose={onClose} queue={queue} taskTitle={taskTitle} later={review} listed={later} />
      {handoff ? <HandoffToast key={handoff} text={handoff} onClose={() => setHandoff(null)} /> : null}
    </>
  );
}

interface ConferenceVisitProps extends Omit<ConferenceJourneyProps, 'session' | 'onClose' | 'later'> {
  entry: ConferenceEntry;
}

/** O item recusado saiu da lista: o aviso diz de qual evidência é, porque a tela mostra outra. */
function noticeFor({ spec, task, evidence }: ConferenceEntry, items: QueueItem[], message?: string): string | undefined {
  const gone = !items.some((item) => item.spec === spec && item.task === task && item.id === evidence);
  if (!message || !gone || items.length === 0) return message;
  return `${taskLabel(spec ?? '', task ?? '')} · ${evidence}: ${message}`;
}

function ConferenceVisit({ entry, ...journey }: ConferenceVisitProps) {
  const queue = useConferenceQueue(journey.version, entry.later);
  const [session, setSession] = useState<Session | null>(null);

  // a fila é lida uma vez por visita: as leituras seguintes não mexem na posição nem no total
  useEffect(() => {
    if (queue.kind === 'ready' && session === null) setSession(sessionOf(queue.data, entry));
  }, [queue, session, entry]);

  if (!session && queue.kind === 'error') return <ErrorState className={styles.state} description={queue.message} onRetry={queue.retry} />;
  if (!session) return <LoadingState className={styles.state} label="Carregando a fila" />;
  const notice = noticeFor(entry, session.items, journey.notice);
  return <ConferenceJourney {...journey} notice={notice} session={session} later={entry.later} onClose={() => navigate('/')} />;
}

/** A releitura da lista depois de um 409: a visita recomeça no item recusado. */
interface Reread {
  address: string;
  visit: number;
  message: string;
  item: QueueItem;
  rejected: string[];
}

/** A tela `/conferir`: percorre em tela cheia a fila de todas as evidências a conferir ou a lista para olhar depois. */
export function ConferencePage({ entry, version }: ConferencePageProps) {
  const [reread, setReread] = useState<Reread | null>(null);
  const address = conferenceHref(entry);
  const last = reread?.address === address ? reread : null;
  // ao sair do endereço o registro morre, para o 409 antigo não voltar na próxima entrada
  if (reread && !last) setReread(null);
  const visit = last?.visit ?? 0;
  const resumed: ConferenceEntry = last ? { spec: last.item.spec, task: last.item.task, evidence: last.item.id, later: true } : entry;

  function onStale(message: string, item: QueueItem, rejected: string[]) {
    setReread({ address, visit: visit + 1, message, item, rejected: [...new Set([...(last?.rejected ?? []), ...rejected])] });
  }

  // no body, como o visor da tarefa: a `.page` da casca tem contenção e prenderia o fixed
  return createPortal(
    <section aria-label="Conferência de evidências" className={`${frameStyles.overlay} ${styles.layout}`}>
      <ConferenceVisit key={`${address}#${visit}`} entry={resumed} version={version} visit={visit} notice={last?.message} rejectedBefore={last?.rejected} onStale={onStale} />
    </section>,
    document.body,
  );
}
