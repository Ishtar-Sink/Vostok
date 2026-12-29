import { useEffect, useId, useState } from 'react';
import { acceptEvidence, rejectEvidence, withdrawReview, type ReviewResult } from '../../../shared/api';
import { Button } from '../../../ui/button/button';
import { Kbd } from '../../../ui/kbd/kbd';
import { ConfirmPopover, type ConfirmPopoverTone } from '../../../ui/confirm-popover/confirm-popover';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import { acceptHint, marksBody, marksState, rejectHint, type Marks } from './review-marks';
import marksStyles from './review-marks.module.css';
import styles from './evidence-review.module.css';

export type ReviewAction = 'aceitar' | 'recusar' | 'retirar';

const ASK: Record<
  ReviewAction,
  { title: string; description: string; fieldLabel: string; placeholder: string; confirmLabel: string; tone: ConfirmPopoverTone; required: boolean }
> = {
  aceitar: {
    title: 'Aceitar a evidência',
    description: 'Observação opcional: fica registrada como aval.',
    fieldLabel: 'Observação',
    placeholder: 'Ex.: a tela bate com o layout aprovado',
    confirmLabel: 'Aceitar',
    tone: 'primary',
    required: false,
  },
  recusar: {
    title: 'Recusar a evidência',
    description: 'Motivo obrigatório: é o que o agente corrige.',
    fieldLabel: 'Motivo da recusa',
    placeholder: 'O que está errado ou falta',
    confirmLabel: 'Recusar',
    tone: 'danger',
    required: true,
  },
  retirar: {
    title: 'Retirar a decisão',
    description: 'Motivo obrigatório, fica no registro. A evidência volta para A conferir.',
    fieldLabel: 'Motivo da retirada',
    placeholder: 'Por que retirar',
    confirmLabel: 'Retirar',
    tone: 'neutral',
    required: true,
  },
};

type Sender = (spec: string, task: string, id: string, sha256: string, texto: string) => Promise<ReviewResult>;

const SEND: Record<ReviewAction, Sender> = {
  aceitar: acceptEvidence,
  recusar: rejectEvidence,
  retirar: withdrawReview,
};

const SEND_WITH_MARKS = { aceitar: acceptEvidence, recusar: rejectEvidence } as const;

/** HTTP 409: o arquivo mudou depois de aberto ou a tarefa saiu da conferência (CB-06). */
const CONFLICT = 409;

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
  /** Quantidade de itens do "Deve acontecer"; com ela, o aceite só liga com todos marcados e nenhum que falhou. */
  must?: number;
  /** Marcas do usuário por número de item. */
  marks?: Marks;
  /** Item da lista para olhar depois: decide como se estivesse a conferir, sem importar o que já está registrado. */
  unseen?: boolean;
  /** Aviso de que a recusa reabre a tarefa; entra no começo da descrição da caixa. */
  reopens?: string;
  /** Visita da lista para olhar depois: o 409 mostra o texto do servidor. */
  listed?: boolean;
}

function Key({ children }: { children: string }) {
  return (
    <Kbd aria-hidden="true" className={styles.key}>
      {children}
    </Kbd>
  );
}

/** Botões do rodapé do modal: Recusar e Aceitar na evidência a conferir, Retirar na já decidida. */
export function ReviewActions({ spec, task, entry, onDone, onChanged, shortcut, onSkip, keys, must = 0, marks, unseen, reopens, listed }: ReviewActionsProps) {
  const hintId = useId();
  const [asking, setAsking] = useState<ReviewAction | null>(null);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState('');
  const status = unseen ? 'a conferir' : entry.review?.status;
  const state = marksState(must, marks ?? {});
  const acceptOff = must > 0 && !state.complete;

  useEffect(() => {
    if (shortcut && status === 'a conferir' && !(shortcut.action === 'aceitar' && acceptOff)) ask(shortcut.action);
  }, [shortcut]);

  if (!entry.id || (status !== 'a conferir' && status !== 'conferida' && status !== 'recusada')) return null;

  function ask(action: ReviewAction) {
    setError('');
    setAsking(action);
  }

  function sendOf(action: ReviewAction, texto: string): Promise<ReviewResult> {
    const body = action === 'retirar' ? undefined : marksBody(marks ?? {});
    const sha256 = entry.review?.sha256 ?? '';
    if (action === 'retirar' || !body || must === 0) return SEND[action](spec, task, entry.id, sha256, texto);
    return SEND_WITH_MARKS[action](spec, task, entry.id, sha256, texto, body);
  }

  function askDescription(action: ReviewAction): string {
    if (action !== 'recusar') return ASK[action].description;
    const description = must > 0 && state.failed.length > 0 ? rejectHint(state) : ASK.recusar.description;
    return reopens ? `${reopens} ${description}` : description;
  }

  async function send(texto: string) {
    if (!asking) return;
    const action = asking;
    setSending(true);
    setError('');
    const result = await sendOf(action, texto);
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
      {status === 'a conferir' && acceptOff ? (
        <p role="status" id={hintId} className={marksStyles.acceptHint} data-failed={state.failed.length > 0}>
          {acceptHint(state)}
        </p>
      ) : null}
      <div className={styles.actions}>
        {status === 'a conferir' ? (
          <>
            {onSkip ? (
              <Button variant="ghost" title="Pular (S)" onClick={onSkip}>
                Pular
                {keys ? <Key>S</Key> : null}
              </Button>
            ) : null}
            <Button variant="secondary" className={styles.reject} title={keys ? 'Recusar (R)' : undefined} onClick={() => ask('recusar')}>
              Recusar
              {keys ? <Key>R</Key> : null}
            </Button>
            <Button variant="primary" title={keys ? 'Aceitar (A)' : undefined} disabled={acceptOff} aria-describedby={acceptOff ? hintId : undefined} onClick={() => ask('aceitar')}>
              Aceitar
              {keys ? <Key>A</Key> : null}
            </Button>
          </>
        ) : (
          <Button variant="ghost" onClick={() => ask('retirar')}>
            {status === 'conferida' ? 'Retirar conferência' : 'Retirar recusa'}
          </Button>
        )}
        {asking ? (
          <ConfirmPopover open {...ASK[asking]} description={askDescription(asking)} keyHints loading={sending} error={error} onCancel={() => setAsking(null)} onConfirm={send} />
        ) : null}
      </div>
    </>
  );
}
