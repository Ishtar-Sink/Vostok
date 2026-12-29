import { useEffect, useMemo, useRef, useState, type HTMLAttributes, type KeyboardEvent, type ReactNode } from 'react';
import { readTextPreview } from '../../../shared/api';
import type { MachineVerdict } from '../../../shared/review-queue-api';
import { onLinkClick } from '../../../shared/router';
import { taskLabel, taskPath } from '../../../shared/work-address';
import { Badge, type BadgeTone } from '../../../ui/badge/badge';
import { Button } from '../../../ui/button/button';
import type { ReviewValue } from '../../../ui';
import { IconButton } from '../../../ui/icon-button/icon-button';
import { CATEGORIES, type EvidenceEntry } from '../evidence-list/evidence-items';
import { EvidenceViewer, TEXT, type TextState } from './evidence-viewer';
import { isUnseen } from './machine-verdict';
import { nextToReview } from './next-to-review';
import { ManualCase } from '../manual-case/manual-case';
import { isManualCase, useManualCase } from '../manual-case/use-manual-case';
import { DecisionPanel } from './decision-panel';
import { RichSide } from './rich-side';
import type { Marks } from './review-marks';
import { ReviewFrame, type ReviewFrameProps } from './review-frame';
import { ReviewActions, type ReviewAction } from './review-actions';
import { ReviewExplanation, type CheckField } from './review-explanation';
import { checksOf, exitCodeOf, failureChecksOf, isVisual, snippetsOf, type SnippetCheck } from './snippet-checks';
import styles from './evidence-review.module.css';

const COPY_MESSAGE_MS = 1500;
const MOBILE = '(max-width: 760px)';
const NO_MARKS: Marks = {};
const SWAPPED = 'A imagem mudou depois de aberta. Confira a nova antes de decidir.';
const NO_TEXT: TextState = { value: null, total: null, failed: false };

function statusBadge(entry: EvidenceEntry): { label: string; tone: BadgeTone } {
  const status = entry.review?.status;
  if (status === 'não gerada') return { label: 'Não gerada', tone: 'neutral' };
  if (status !== 'a conferir' && status !== 'recusada' && status !== 'conferida') return { label: 'Sem aval', tone: 'neutral' };
  const category = CATEGORIES.find((item) => item.id === entry.category);
  const label = status === 'a conferir' ? 'A conferir' : status === 'recusada' ? 'Recusada' : 'Conferida';
  return { label, tone: category?.tone ?? 'neutral' };
}

function isRich({ notes }: EvidenceEntry): boolean {
  const lists = [notes.must, notes.prepare, notes.steps, notes.before, notes.edgeItems];
  return Boolean(notes.objective || notes.done || notes.failsIf || notes.edges || lists.some((list) => list?.length));
}

function readsText(entry: EvidenceEntry): boolean {
  return Boolean(entry.file) && TEXT.test(entry.name) && !(entry.manual && !entry.manual.attached);
}

function useEvidenceText(entry: EvidenceEntry, reload: number): TextState {
  const [text, setText] = useState<TextState>(NO_TEXT);
  useEffect(() => {
    setText(NO_TEXT);
    if (!readsText(entry) || !entry.file) return;
    if (entry.file.size === 0) {
      setText({ value: '', total: null, failed: false });
      return;
    }
    let alive = true;
    readTextPreview(entry.file.path)
      .then((preview) => alive && setText({ value: preview.text, total: preview.total, failed: false }))
      .catch(() => alive && setText({ value: null, total: null, failed: true }));
    return () => {
      alive = false;
    };
  }, [entry.name, reload]);
  return text;
}

/** Conta as trocas do arquivo com o item aberto, para a tela nunca mostrar o antigo com o hash do novo. */
function useSwaps({ name, review }: EvidenceEntry): number {
  const sha = review?.sha256;
  const [held, setHeld] = useState({ name, sha, swaps: 0 });
  const same = held.name === name;
  if (!same || held.sha !== sha) setHeld({ name, sha, swaps: same ? held.swaps + 1 : 0 });
  return same ? held.swaps : 0;
}

function useCopyMessage() {
  const [message, setMessage] = useState({ text: '', ok: true });
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  function show(text: string, ok: boolean) {
    setMessage({ text, ok });
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setMessage({ text: '', ok: true }), COPY_MESSAGE_MS);
  }
  function copy(value: string) {
    const clipboard = navigator.clipboard;
    if (!clipboard?.writeText) {
      show('Não foi possível copiar', false);
      return;
    }
    clipboard.writeText(value).then(
      () => show(`Copiado: ${value}`, true),
      () => show('Não foi possível copiar', false),
    );
  }
  return { message, copy };
}

export interface ReviewViewerProps {
  spec: string;
  task: string;
  /** Status da tarefa: concluída (`done`) não mostra as ações. */
  taskStatus: string;
  /** Evidências por onde ‹ › e ← → navegam: as das categorias filtradas, na ordem da lista. */
  entries: EvidenceEntry[];
  current: EvidenceEntry;
  onNavigate: (name: string) => void;
  onClose: () => void;
  rootProps?: HTMLAttributes<HTMLDivElement>;
  /** Navegação da fila da tela `/conferir`: troca a da tarefa no rodapé, nas setas e depois da decisão. */
  queue?: QueueNavigation;
  /** Tarefa arquivada: só leitura, sem as ações. */
  archived?: boolean;
  /** Mostra "Continuar na fila" no rodapé. */
  onContinueQueue?: () => void;
  /** Tela cheia da fila: mostra no topo da explicação a spec e a tarefa, com link, e o tipo da evidência ao lado do ID. */
  origin?: { taskTitle: string };
  /** Visita da lista para olhar depois; ausente na fila de conferência e na tarefa. */
  later?: LaterReview;
}

export interface LaterReview {
  verdict: MachineVerdict | null;
  /** Mensagem do servidor que motivou a releitura da lista. */
  notice?: string;
  /** Conta as releituras, para o navegador não mostrar a imagem antiga. */
  visit: number;
  /** A gravação foi recusada porque a lista mudou. */
  onStale: (message: string) => void;
}

export interface QueueNavigation {
  /** Posição mostrada no rodapé, como "9 de 40". */
  position: string;
  /** Sem a função, o botão Anterior fica desligado. */
  onPrevious?: () => void;
  /** Sem a função, o botão Próxima fica desligado. */
  onNext?: () => void;
  /** Chamado depois de gravar a decisão: a fila segue para a próxima ou para o encerramento. */
  onDecided: (action: 'aceitar' | 'recusar') => void;
  /** Manda a evidência para o fim da fila, sem decidir. */
  onSkip?: () => void;
  /** Chamado depois de retirar uma decisão. */
  onWithdrawn?: () => void;
}

function eyebrowOf(entry: EvidenceEntry, withType: boolean): ReactNode {
  if (!entry.id) return undefined;
  if (!withType) return entry.id;
  return (
    <span className={styles.idType}>
      {entry.id}
      <Badge tone="neutral">{entry.kindLabel}</Badge>
    </span>
  );
}

function OriginLine({ spec, task, taskTitle }: { spec: string; task: string; taskTitle: string }) {
  return (
    <p className={styles.origin}>
      <a href={taskPath(spec, task)} onClick={onLinkClick} title={`Abrir a página da ${task}`}>
        {taskLabel(spec, task)}
      </a>
      {taskTitle ? ` · ${taskTitle}` : null}
    </p>
  );
}

function reopenWarning(spec: string, task: string): string {
  const first = `Recusar reabre a tarefa ${task}, que volta para execução.`;
  return spec === task ? first : `${first} Se a spec já foi entregue, ela volta a planejada.`;
}

/** O veredicto é do arquivo que a lista leu: trocado, ele não vale mais. */
function verdictShown(later: LaterReview, { review }: EvidenceEntry, swaps: number): MachineVerdict | null {
  return swaps > 0 || review?.status === 'a conferir' ? null : later.verdict;
}

/** Visor da conferência: a explicação da evidência à esquerda e a evidência aberta à direita. */
export function ReviewViewer({ spec, task, taskStatus, entries, current, onNavigate, onClose, rootProps, queue, archived = false, onContinueQueue, origin, later }: ReviewViewerProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const [reload, setReload] = useState(later?.visit ?? 0);
  const [notice, setNotice] = useState<{ text: string; alert: boolean } | null>(null);
  const [shortcut, setShortcut] = useState<{ action: 'aceitar' | 'recusar'; n: number } | undefined>();
  const swaps = useSwaps(current);
  const version = reload + swaps;
  const text = useEvidenceText(current, version);
  const manual = isManualCase(current);
  const manualCase = useManualCase(manual && !archived ? { spec, task, id: current.id } : null, version);
  const [active, setActive] = useState<{ field: CheckField; id: string } | null>(null);
  const [pane, setPane] = useState<ReviewFrameProps['pane']>('side');
  const { message, copy } = useCopyMessage();
  const [held, setHeld] = useState<{ name: string; marks: Marks }>({ name: current.name, marks: {} });
  const markKey = later ? `${current.name}#${swaps}` : current.name;
  const marks = held.name === markKey ? held.marks : NO_MARKS;
  const must = current.notes.must ?? [];
  const rich = isRich(current);
  const unseen = later !== undefined && !archived && isUnseen(current.review, taskStatus);
  const pending = unseen || current.review?.status === 'a conferir';
  const actionable = !archived && (unseen || taskStatus !== 'done');
  const editable = pending && actionable;
  const shown = manualCase.progress?.sha256;
  const unread = manual && pending && !shown;
  // o hash que decide é o dos anexos que estão na tela
  const decided = shown && current.review?.status === 'a conferir' ? { ...current, review: { ...current.review, sha256: shown } } : current;

  function mark(item: number, value: ReviewValue | null) {
    const next = { ...marks };
    if (value === null) delete next[item];
    else next[item] = value;
    setHeld({ name: markKey, marks: next });
  }

  useEffect(() => {
    setActive(null);
    setPane('side');
    setNotice(later?.notice ? { text: later.notice, alert: true } : null);
  }, [current.name]);

  useEffect(() => {
    if (later && swaps > 0) setNotice({ text: SWAPPED, alert: true });
  }, [swaps]);

  const checks = useMemo<Record<CheckField, SnippetCheck[]>>(() => {
    if (isVisual(current.kindLabel)) return { excerpt: [], failure: [] };
    const log = text.value ?? '';
    return {
      excerpt: checksOf(log, snippetsOf(current.notes.excerpt), true),
      failure: failureChecksOf(log, current.notes.failure, current.notes.excerpt),
    };
  }, [current, text.value]);

  const logNote = !readsText(current)
    ? manual ? 'O caso manual segue o roteiro, sem verificação automática.' : 'Esta evidência não é texto: confira abrindo o arquivo.'
    : text.failed
      ? 'Não foi possível ler o log.'
      : text.value === null
        ? 'Lendo o log…'
        : '';

  const lineMarks = useMemo(() => {
    const map = new Map<number, 'good' | 'bad'>();
    for (const check of checks.excerpt) if (check.tone === 'good') for (const line of check.lines) map.set(line, 'good');
    // a falha vence quando a mesma linha é trecho e falha
    for (const check of checks.failure) if (check.tone === 'bad') for (const line of check.lines) map.set(line, 'bad');
    return map;
  }, [checks]);

  function seek(seconds: number) {
    const video = rootRef.current?.querySelector<HTMLVideoElement>('video');
    if (!video) return;
    video.currentTime = seconds;
    if (window.matchMedia?.(MOBILE)?.matches) setPane('main');
  }

  const hits = useMemo(() => {
    const check = active ? checks[active.field].find((item) => item.id === active.id) : undefined;
    return new Set(check?.lines ?? []);
  }, [active, checks]);

  function select(field: CheckField, check: SnippetCheck) {
    if (active?.field === field && active.id === check.id) {
      setActive(null);
      return;
    }
    setActive({ field, id: check.id });
    copy(check.label);
    if (check.lines.length > 0 && window.matchMedia?.(MOBILE)?.matches) setPane('main');
  }

  const index = entries.findIndex((item) => item.name === current.name);
  const previous = index > 0 ? entries[index - 1] : undefined;
  const next = index === -1 ? entries[0] : entries[index + 1];
  const goPrevious = queue ? queue.onPrevious : previous && (() => onNavigate(previous.name));
  const goNext = queue ? queue.onNext : next && (() => onNavigate(next.name));
  const position = queue ? queue.position : index >= 0 ? `${index + 1} de ${entries.length}` : '';

  function onKeys(event: KeyboardEvent<HTMLDivElement>) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    if ((event.target as Element).closest?.('input, textarea')) return;
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
      const go = event.key === 'ArrowLeft' ? goPrevious : goNext;
      event.preventDefault();
      go?.();
      return;
    }
    const key = event.key.toLowerCase();
    if (!queue || (event.target as Element).closest?.('[role="dialog"]')) return;
    if (key === 's' && (pending || later !== undefined)) {
      event.preventDefault();
      queue.onSkip?.();
      return;
    }
    if (!pending || unread || (key !== 'a' && key !== 'r')) return;
    event.preventDefault();
    setShortcut((previous) => ({ action: key === 'a' ? 'aceitar' : 'recusar', n: (previous?.n ?? 0) + 1 }));
  }

  function done(action: ReviewAction) {
    if (action === 'retirar') {
      queue?.onWithdrawn?.();
      setNotice({ text: 'Decisão retirada: a evidência volta para A conferir.', alert: false });
      return;
    }
    if (queue) {
      queue.onDecided(action);
      return;
    }
    const following = nextToReview(entries, current.name);
    if (following) onNavigate(following.name);
    else setNotice({ text: 'Não há outra evidência a conferir neste filtro.', alert: false });
  }

  function changed(message: string) {
    if (later) {
      later.onStale(message);
      return;
    }
    setNotice({ text: message, alert: true });
    setReload((value) => value + 1);
  }

  const badge: { label: string; tone: BadgeTone } = unseen && current.review?.status === 'conferida' ? { label: 'Aprovada pela máquina', tone: 'info' } : statusBadge(current);
  const evidenceViewer = <EvidenceViewer entry={current} text={text} hits={hits} marks={lineMarks} version={version} />;

  return (
    <ReviewFrame
      title={current.title}
      eyebrow={eyebrowOf(current, Boolean(origin))}
      status={<Badge tone={badge.tone}>{badge.label}</Badge>}
      onClose={onClose}
      pane={pane}
      onPaneChange={setPane}
      onKeyDown={onKeys}
      rootRef={rootRef}
      rootProps={rootProps}
      side={
        <>
          {origin ? <OriginLine spec={spec} task={task} taskTitle={origin.taskTitle} /> : null}
          {rich ? <RichSide entry={current} log={text.value} /> : null}
          <ReviewExplanation key={current.name} hideCovers={rich} exitCode={exitCodeOf(text.value)} onSeek={seek} entry={current} checks={checks} logNote={logNote} active={active} onSelect={select} copied={message} verdict={unseen ? verdictShown(later, current, swaps) : undefined} />
        </>
      }
      main={
        manual ? (
          <ManualCase entry={current} marks={marks} editable={editable} onMark={mark} state={manualCase} taskStatus={taskStatus} archived={archived} oldFile={evidenceViewer} />
        ) : rich ? (
          <DecisionPanel entry={current} marks={marks} editable={editable} onMark={mark}>
            {evidenceViewer}
          </DecisionPanel>
        ) : (
          evidenceViewer
        )
      }
      footer={
        <>
          <nav aria-label="Navegar entre as evidências" className={styles.nav}>
            <IconButton variant="secondary" icon="‹" className={styles.navButton} aria-label="Anterior (←)" title="Anterior (←)" disabled={!goPrevious} onClick={() => goPrevious?.()} />
            <span className={styles.position}>{position}</span>
            <IconButton variant="secondary" icon="›" className={styles.navButton} aria-label="Próxima (→)" title="Próxima (→)" disabled={!goNext} onClick={() => goNext?.()} />
          </nav>
          {notice ? (
            <p role={notice.alert ? 'alert' : 'status'} className={styles.statusNote}>
              {notice.text}
            </p>
          ) : null}
          {onContinueQueue ? (
            <Button variant="secondary" onClick={onContinueQueue}>
              Continuar na fila
            </Button>
          ) : null}
          {!unseen && (later || archived) && queue?.onSkip ? (
            <Button variant="ghost" title="Pular (S)" onClick={queue.onSkip}>
              Pular
            </Button>
          ) : null}
          {actionable && !unread ? (
            <ReviewActions
              spec={spec}
              task={task}
              entry={decided}
              onDone={done}
              onChanged={changed}
              shortcut={shortcut}
              onSkip={queue?.onSkip}
              keys={Boolean(queue)}
              must={editable ? must.length : undefined}
              marks={editable ? marks : undefined}
              unseen={unseen}
              listed={later !== undefined}
              reopens={unseen && taskStatus === 'done' ? reopenWarning(spec, task) : undefined}
            />
          ) : null}
        </>
      }
    />
  );
}
