import { useEffect, useId, useRef, useState } from 'react';
import { acceptEvidence, rejectEvidence, withdrawReview, type ReviewResult } from '../../../shared/api';
import { blockEvidence } from '../../../shared/review-api';
import { Button } from '../../../ui/button/button';
import { ConfirmPopover } from '../../../ui/confirm-popover/confirm-popover';
import { awaitsDecision, type EvidenceEntry } from '../evidence-list/evidence-items';
import type { ManualResult } from '../manual-case/manual-api';
import { isManualCase } from '../manual-case/use-manual-case';
import { DecisionButtons } from './decision-buttons';
import { askTexts, blockHint, blockReason, type Notes, type ReviewAction } from './review-ask';
import { acceptHint, marksBody, marksState, sameMarks, type Marks } from './review-marks';
import marksStyles from './review-marks.module.css';
import styles from './evidence-review.module.css';

type Sender = (spec: string, task: string, id: string, sha256: string, texto: string) => Promise<ReviewResult>;

const SEND: Record<ReviewAction, Sender> = {
  aceitar: acceptEvidence,
  recusar: rejectEvidence,
  bloquear: blockEvidence,
  retirar: withdrawReview,
};

const SEND_WITH_MARKS = { aceitar: acceptEvidence, recusar: rejectEvidence, bloquear: blockEvidence } as const;

/** Botão de retirar de cada decisão; o estado fora daqui não tem decisão a retirar. */
const WITHDRAW_LABELS: Partial<Record<string, string>> = {
  conferida: 'Retirar conferência',
  recusada: 'Retirar recusa',
  bloqueada: 'Retirar bloqueio',
};

/** HTTP 409: o arquivo mudou depois de aberto ou a tarefa saiu da conferência (CB-06). */
const CONFLICT = 409;

const MARKS_CHANGED = 'As marcas mudaram durante a gravação. Confira e confirme de novo.';

const NO_ITEMS: readonly string[] = [];
const NO_MARKS: Marks = {};
const NO_NOTES: Notes = {};

export interface ReviewActionsProps {
  spec: string;
  task: string;
  entry: EvidenceEntry;
  /** Chamado depois de gravar a decisão. */
  onDone: (action: ReviewAction) => void;
  /** Chamado quando o servidor recusa porque a evidência mudou; a caixa fecha. */
  onChanged: (message: string) => void;
  /** Atalho do teclado: abre a caixa de aceite ou de recusa (cada tecla traz um `n` novo). */
  shortcut?: { action: 'aceitar' | 'recusar'; n: number };
  /** Manda a evidência para o fim da fila, pelo botão Pular. */
  onSkip?: () => void;
  /** Mostra as dicas de tecla nos botões do rodapé (conferência em tela cheia). */
  keys?: boolean;
  /** Itens que o aceite exige marcados, sem nenhum que falhou. */
  required?: readonly string[];
  /** Marcas do usuário por código do item. */
  marks?: Marks;
  /** Notas por item do teste manual. */
  notes?: Notes;
  /** Grava o que falta antes de decidir; sem sucesso, a decisão não segue. */
  prepare?: () => Promise<ManualResult | null>;
  /** Item da lista para olhar depois: decide como se estivesse a conferir, sem importar o que já está registrado. */
  unseen?: boolean;
  /** Aviso de que a recusa reabre a tarefa; entra no começo da descrição da caixa. */
  reopens?: string;
  /** Visita da lista para olhar depois: o 409 mostra o texto do servidor. */
  listed?: boolean;
}

/** Botões do rodapé do modal: as decisões na evidência que espera uma e Retirar na já decidida. */
export function ReviewActions({ spec, task, entry, onDone, onChanged, shortcut, onSkip, keys, required = NO_ITEMS, marks = NO_MARKS, notes = NO_NOTES, prepare, unseen, reopens, listed }: ReviewActionsProps) {
  const hintId = useId();
  const latestMarks = useRef(marks);
  latestMarks.current = marks;
  const [asking, setAsking] = useState<ReviewAction | null>(null);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState('');
  const manual = isManualCase(entry);
  const open = unseen || awaitsDecision(entry.review?.status);
  const withdrawLabel = WITHDRAW_LABELS[entry.review?.status ?? ''];
  const state = marksState(required, marks);
  const onlyBlocked = state.blocked.length > 0 && state.failed.length === 0;
  const reasonHint = onlyBlocked ? blockHint(state, notes) : '';
  const hint = reasonHint || acceptHint(state);

  useEffect(() => {
    if (!shortcut || !open) return;
    if (shortcut.action === 'aceitar' ? state.complete : !onlyBlocked) ask(shortcut.action);
  }, [shortcut]);

  if (!entry.id || (!open && !withdrawLabel)) return null;

  function ask(action: ReviewAction) {
    setError('');
    setAsking(action);
  }

  function sendOf(action: ReviewAction, texto: string, sha256: string): Promise<ReviewResult> {
    // sem item bloqueado, o bloqueio vale pelo motivo, e o servidor recusa as marcas
    const unmarked = action === 'retirar' || (action === 'bloquear' && state.blocked.length === 0);
    const body = unmarked ? undefined : marksBody(marks);
    if (action === 'retirar' || !body) return SEND[action](spec, task, entry.id, sha256, texto);
    return SEND_WITH_MARKS[action](spec, task, entry.id, sha256, texto, body);
  }

  async function decide(action: ReviewAction, texto: string): Promise<ReviewResult> {
    const prepared = prepare ? await prepare() : null;
    if (prepared && !prepared.ok) return { ok: false, status: 0, message: prepared.message };
    if (prepare && !sameMarks(marks, latestMarks.current)) return { ok: false, status: 0, message: MARKS_CHANGED };
    return sendOf(action, texto, prepared?.progress.sha256 ?? entry.review?.sha256 ?? '');
  }

  async function send(texto: string) {
    if (!asking) return;
    const action = asking;
    setSending(true);
    setError('');
    const result = await decide(action, texto);
    setSending(false);
    if (result.ok) {
      setAsking(null);
      onDone(action);
    } else if (result.status === CONFLICT) {
      setAsking(null);
      onChanged(listed && result.served ? result.served : result.message);
    } else {
      setError(result.message);
    }
  }

  return (
    <>
      {open && hint ? (
        <p role="status" id={hintId} className={marksStyles.acceptHint} data-failed={state.failed.length > 0}>
          {hint}
        </p>
      ) : null}
      <div className={styles.actions}>
        {open ? (
          <DecisionButtons
            onAsk={ask}
            canReject={!onlyBlocked}
            canBlock={onlyBlocked || (manual && required.length === 0 && state.failed.length === 0)}
            acceptOff={!state.complete}
            blockOff={reasonHint !== ''}
            hintId={hintId}
            onSkip={onSkip}
            keys={keys}
          />
        ) : (
          <Button variant="ghost" onClick={() => ask('retirar')}>
            {withdrawLabel}
          </Button>
        )}
        {asking ? (
          <ConfirmPopover
            open
            {...askTexts(asking, { state, manual, reopens })}
            initialText={asking === 'bloquear' ? blockReason(state, notes) : undefined}
            keyHints
            loading={sending}
            error={error}
            onCancel={() => setAsking(null)}
            onConfirm={send}
          />
        ) : null}
      </div>
    </>
  );
}
