import { useEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import { useConferenceQueue } from '../../shared/review-queue-api';
import { navigate } from '../../shared/router';
import type { ConferenceEntry } from '../../shared/work-address';
import { Button, EmptyState, ErrorState, LoadingState, Toast, ToastRegion } from '../../ui';
import frameStyles from '../task/evidence-review/review-frame.module.css';
import { ConferenceEvidence } from './conference-evidence';
import { ConferenceProgress } from './conference-progress';
import { handoffText, itemKey, nextUndecided, sessionOf, skipToEnd, type Decision, type Session } from './conference-queue';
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
  const live: Session = { ...session, items };
  const current = items[index];

  function go(target: number) {
    setHandoff(null);
    setIndex(target);
  }

  function decided(action: 'aceitar' | 'recusar'): boolean {
    const updated = new Map(decisions).set(itemKey(current), action === 'aceitar' ? 'aceita' : 'recusada');
    setDecisions(updated);
    const target = nextUndecided(items, index, updated);
    if (target === null) return false;
    const following = items[target];
    const changesTask = following.spec !== current.spec || following.task !== current.task;
    setHandoff(changesTask ? handoffText(live, updated, current, following, skipped) : null);
    setIndex(target);
    return true;
  }

  function skip(): boolean {
    const moved = skipToEnd(items, index, decisions);
    if (!moved) return false;
    const marked = new Set(skipped).add(itemKey(current));
    const following = moved.items[moved.index];
    const changesTask = following.spec !== current.spec || following.task !== current.task;
    setSkipped(marked);
    setItems(moved.items);
    setIndex(moved.index);
    setHandoff(changesTask ? handoffText({ ...session, items: moved.items }, decisions, current, following, marked) : null);
    return true;
  }

  function withdrawn() {
    const rest = new Map(decisions);
    rest.delete(itemKey(current));
    setDecisions(rest);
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
      <ConferenceEvidence key={itemKey(current)} item={current} version={version} onClose={onClose} queue={queue} />
      {handoff ? (
        <ToastRegion className={styles.handoff}>
          <Toast tone="info">{handoff}</Toast>
        </ToastRegion>
      ) : null}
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
    if (session.items.length === 0) {
      return (
        <EmptyState
          className={styles.state}
          title="Sem evidências a conferir"
          description="Nada espera o seu aval agora."
          action={<Button onClick={close}>Voltar ao Início</Button>}
        />
      );
    }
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
