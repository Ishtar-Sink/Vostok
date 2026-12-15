import { useEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import { useConferenceQueue } from '../../shared/review-queue-api';
import { navigate } from '../../shared/router';
import type { ConferenceEntry } from '../../shared/work-address';
import { ErrorState, LoadingState } from '../../ui';
import frameStyles from '../task/evidence-review/review-frame.module.css';
import { ConferenceEnd } from './conference-end';
import { ConferenceEvidence } from './conference-evidence';
import { ConferenceProgress } from './conference-progress';
import { handoffText, itemKey, nextUndecided, sameTask, sessionOf, settledKeys, skipToEnd, type Decision, type QueueItem, type Session } from './conference-queue';
import { HandoffToast } from './handoff-toast';
import styles from './conference-page.module.css';

export interface ConferencePageProps {
  entry: ConferenceEntry;
  version: number;
}

interface ConferenceJourneyProps {
  session: Session;
  version: number;
  onClose: () => void;
}

function ConferenceJourney({ session, version, onClose }: ConferenceJourneyProps) {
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
    setHandoff(null);
    setIndex(target);
  }

  function follow(target: number, order: QueueItem[], results: ReadonlyMap<string, Decision>, marked: ReadonlySet<string>) {
    const following = order[target];
    setHandoff(sameTask(following, current) ? null : handoffText({ ...session, items: order }, results, current, following, marked));
    setItems(order);
    setIndex(target);
  }

  function decided(action: 'aceitar' | 'recusar') {
    const updated = new Map(decisions).set(itemKey(current), action === 'aceitar' ? 'aceita' : 'recusada');
    setDecisions(updated);
    const target = nextUndecided(items, index, settledKeys(updated, skipped));
    if (target === null) setEnded(true);
    else follow(target, items, updated, skipped);
  }

  function skip() {
    const marked = new Set(skipped).add(itemKey(current));
    setSkipped(marked);
    const moved = skipToEnd(items, index, settledKeys(decisions, marked));
    if (moved) follow(moved.index, moved.items, decisions, marked);
    else setEnded(true);
  }

  function reviewSkipped() {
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
  }

  if (ended) {
    return <ConferenceEnd session={session} decisions={decisions} skipped={skipped} version={version} onReviewSkipped={reviewSkipped} onClose={onClose} />;
  }

  const queue = {
    position: `${index + 1} de ${items.length}`,
    onPrevious: index > 0 ? () => go(index - 1) : undefined,
    onNext: index < items.length - 1 ? () => go(index + 1) : undefined,
    onDecided: decided,
    onSkip: skip,
    onWithdrawn: withdrawn,
  };

  return (
    <>
      <ConferenceProgress session={live} index={index} decisions={decisions} />
      <ConferenceEvidence key={itemKey(current)} item={current} version={version} onClose={onClose} queue={queue} taskTitle={taskTitle} />
      {handoff ? <HandoffToast key={handoff} text={handoff} onClose={() => setHandoff(null)} /> : null}
    </>
  );
}

/** A tela `/conferir`: percorre em tela cheia a fila de todas as evidências a conferir. */
export function ConferencePage({ entry, version }: ConferencePageProps) {
  const queue = useConferenceQueue(version);
  const [session, setSession] = useState<Session | null>(null);

  // a fila é lida uma vez por visita: as leituras seguintes não mexem na posição nem no total
  useEffect(() => {
    if (queue.kind === 'ready' && session === null) setSession(sessionOf(queue.data, entry));
  }, [queue, session, entry]);

  const close = () => navigate('/');

  function body() {
    if (!session && queue.kind === 'error') return <ErrorState className={styles.state} description={queue.message} onRetry={queue.retry} />;
    if (!session) return <LoadingState className={styles.state} label="Carregando a fila" />;
    return <ConferenceJourney session={session} version={version} onClose={close} />;
  }

  // no body, como o visor da tarefa: a `.page` da casca tem contenção e prenderia o fixed
  return createPortal(
    <section aria-label="Conferência de evidências" className={`${frameStyles.overlay} ${styles.layout}`}>
      {body()}
    </section>,
    document.body,
  );
}
