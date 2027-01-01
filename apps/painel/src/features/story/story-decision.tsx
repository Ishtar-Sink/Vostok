import { useId, useState } from 'react';
import type { SpecDetail } from '../../shared/api';
import { ItemCard, ItemCardSection } from '../../shared/item-page/item-card';
import { onLinkClick } from '../../shared/router';
import { isClosedTask } from '../../shared/status';
import type { StoryDecided, StoryDetail, StoryTask } from '../../shared/story-api';
import { acceptStory, rejectStory, type StoryFailure, type StoryResult } from '../../shared/story-decision-api';
import { Button } from '../../ui/button/button';
import { Dialog } from '../../ui/dialog/dialog';
import { StoryContinue } from './story-continue';
import { lookHref, printsText } from './story-criteria';
import { withoutCodeMarks } from './story-map';
import styles from './story-page.module.css';
import { chosenTasks, StoryRejectForm, type RejectDraft } from './story-reject-form';

type Action = 'accept' | 'reject';

const NO_ANSWER = 0;
const FAILED = 500;
/** Falhas em que a tela pode estar velha e a história é lida de novo. */
const RELOADING = [404, 409, FAILED];
/** Falhas em que o mesmo envio pode ser repetido. */
const REPEATABLE = [NO_ANSWER, FAILED];
const EMPTY_DRAFT: RejectDraft = { reason: '', tasks: [] };
const CLOSED_STORIES = ['accepted', 'cancelled'];

function failureText({ status, message }: StoryFailure): string {
  const withMessage = (text: string) => [text, message].filter(Boolean).join(' ');
  switch (status) {
    case NO_ANSWER:
      return 'Sem conexão com o painel. O texto escrito continua aqui; repita o envio.';
    case 400:
      return message || 'O painel recusou o envio.';
    case 403:
      return 'O painel recusou a gravação: recarregue a página.';
    case 404:
      return 'Esta história não existe mais.';
    case 409:
      return withMessage('A história mudou e nada foi gravado. Confira de novo antes de decidir.');
    default:
      return withMessage('O painel não concluiu a gravação. Confira o que ficou gravado antes de repetir.');
  }
}

/** Envia a decisão, um envio por vez, e guarda a falha ou a resposta. */
function useDecision(story: StoryDetail, onReload: () => void) {
  const [sending, setSending] = useState(false);
  const [failure, setFailure] = useState<(StoryFailure & { action: Action }) | null>(null);
  const [saved, setSaved] = useState<StoryDecided | null>(null);

  async function send(action: Action, request: () => Promise<StoryResult>): Promise<boolean> {
    if (sending) return false;
    setSending(true);
    setFailure(null);
    const answer = await request();
    setSending(false);
    if (answer.ok) setSaved(answer.story);
    else setFailure({ ...answer, action });
    if (answer.ok || RELOADING.includes(answer.status)) onReload();
    return answer.ok;
  }

  return { sending, failure, result: saved && isOutdated(saved, story) ? null : saved, send };
}

/** Houve outra decisão, ou a história está pronta de novo; a leitura atrasada tem uma decisão a menos que a resposta. */
function isOutdated(saved: StoryDecided, { state, decisions }: StoryDetail): boolean {
  const newer = decisions.length - saved.decisions.length;
  return newer > 0 || (newer === 0 && state === 'ready');
}

/** A história é a última quando o aceite dela conclui a spec. */
const isLast = ({ stories = [], tasks }: SpecDetail, { id }: StoryDetail): boolean =>
  stories.every((other) => other.id === id || CLOSED_STORIES.includes(other.state)) && tasks.every((task) => isClosedTask(task.status));

interface AcceptDialogProps {
  story: StoryDetail;
  spec: string;
  last: boolean;
  open: boolean;
  onConfirm: () => void;
  onClose: () => void;
}

function AcceptDialog({ story, spec, last, open, onConfirm, onClose }: AcceptDialogProps) {
  const look = lookHref(spec, story);
  const count = story.to_look.length;
  return (
    <Dialog
      open={open}
      title={`Aceitar a ${story.id}?`}
      onClose={onClose}
      actions={
        <>
          <Button data-autofocus="" onClick={onClose}>Cancelar</Button>
          <Button variant="primary" onClick={onConfirm}>Confirmar aceite</Button>
        </>
      }
    >
      <p className={styles.line}>{withoutCodeMarks(story.title)}</p>
      {look ? (
        <p className={styles.line}>
          {`${printsText(count)} ${count === 1 ? 'aprovado' : 'aprovados'} pela máquina ainda não ${count === 1 ? 'olhado' : 'olhados'}. `}
          <a href={look} className={styles.link} onClick={onLinkClick}>Conferir os prints</a>
        </p>
      ) : null}
      {last ? <p className={styles.line}>É a última história: a spec será concluída.</p> : null}
    </Dialog>
  );
}

interface DecisionButtonsProps {
  story: StoryDetail;
  sending: boolean;
  onAccept: () => void;
  onReject: () => void;
}

function DecisionButtons({ story, sending, onAccept, onReject }: DecisionButtonsProps) {
  const reasonsId = useId();
  const blocked = story.blockers.length > 0;
  return (
    <>
      <div className={styles.actions}>
        <Button variant="primary" disabled={blocked} loading={sending} aria-describedby={blocked ? reasonsId : undefined} onClick={onAccept}>Aceitar história</Button>
        <Button disabled={sending} onClick={onReject}>Recusar</Button>
      </div>
      {blocked ? (
        <div id={reasonsId}>
          <p className={styles.line}>Aceite bloqueado:</p>
          <ul className={styles.reasons}>{story.blockers.map((reason) => <li key={reason}>{reason}</li>)}</ul>
        </div>
      ) : null}
    </>
  );
}

interface ResendAcceptProps {
  sending: boolean;
  onResend: () => void;
}

function ResendAccept({ sending, onResend }: ResendAcceptProps) {
  return (
    <div className={styles.actions}>
      <span>A spec ainda não foi marcada como concluída.</span>
      <Button loading={sending} onClick={onResend}>Reenviar o aceite</Button>
    </div>
  );
}

interface StoryDecisionProps {
  detail: SpecDetail;
  story: StoryDetail;
  /** A história sumiu da última leitura: nada pode ser enviado. */
  readOnly: boolean;
  onReload: () => void;
}

/** O cartão da decisão: aceitar, recusar e, depois de gravada, como continuar. */
export function StoryDecision(props: StoryDecisionProps) {
  if (!props.detail.archived) return <OpenDecision {...props} />;
  return (
    <ItemCard>
      <ItemCardSection title="Decisão">
        <p className={styles.line}>Spec arquivada: a história só pode ser lida.</p>
      </ItemCardSection>
    </ItemCard>
  );
}

/** O que a pessoa pode fazer agora, pela última leitura e pela resposta do último envio. */
function allowed({ detail, story, readOnly }: StoryDecisionProps, { failure, result }: ReturnType<typeof useDecision>) {
  const open = !readOnly && result === null;
  const decidable = open && story.state === 'ready';
  return {
    decidable,
    // O aceite gravou a história, mas a spec ficou sem a marca: repetir o aceite a conclui.
    unmarked: open && story.state === 'accepted' && detail.meta.status === 'planned' && isLast(detail, story),
    canReject: decidable || (open && failure?.action === 'reject' && REPEATABLE.includes(failure.status)),
    decided: result !== null || story.state === 'accepted' || story.state === 'rejected',
  };
}

/** O rascunho da recusa, que só some depois de gravada. */
function useRejection(tasks: StoryTask[], submit: (draft: RejectDraft) => Promise<boolean>) {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState(EMPTY_DRAFT);
  const send = async () => {
    if (!(await submit({ reason: draft.reason.trim(), tasks: chosenTasks(tasks, draft) }))) return;
    setDraft(EMPTY_DRAFT);
    setOpen(false);
  };
  return { open, setOpen, draft, setDraft, send };
}

function OpenDecision(props: StoryDecisionProps) {
  const { detail, story, onReload } = props;
  const spec = detail.meta.id;
  const target = { spec, story: story.id, version: story.version };
  const doneTasks = story.tasks.filter((task) => task.status === 'done');
  const decision = useDecision(story, onReload);
  const { sending, failure, result, send } = decision;
  const [confirming, setConfirming] = useState(false);
  const rejection = useRejection(doneTasks, ({ reason, tasks }) => send('reject', () => rejectStory(target, reason, tasks)));
  const { decidable, unmarked, canReject, decided } = allowed(props, decision);
  const errorOf = (action: Action) => (failure?.action === action ? failureText(failure) : '');
  const acceptError = errorOf('accept');
  const accept = () => {
    setConfirming(false);
    void send('accept', () => acceptStory(spec, story.id, story.version));
  };
  const asks = decidable || unmarked || rejection.open || acceptError !== '';
  if (!asks && !decided) return null;
  return (
    <ItemCard>
      {asks ? (
        <ItemCardSection title="Decisão">
          {decidable && !rejection.open ? <DecisionButtons story={story} sending={sending} onAccept={() => setConfirming(true)} onReject={() => rejection.setOpen(true)} /> : null}
          {unmarked ? <ResendAccept sending={sending} onResend={accept} /> : null}
          {acceptError ? <p role="alert" className={styles.error}>{acceptError}</p> : null}
          {rejection.open ? <StoryRejectForm tasks={doneTasks} draft={rejection.draft} canSend={canReject} sending={sending} error={errorOf('reject')} onChange={rejection.setDraft} onSend={() => void rejection.send()} onClose={() => rejection.setOpen(false)} /> : null}
        </ItemCardSection>
      ) : null}
      {decided ? <StoryContinue story={story} result={result} /> : null}
      <AcceptDialog story={story} spec={spec} last={isLast(detail, story)} open={confirming && decidable} onConfirm={accept} onClose={() => setConfirming(false)} />
    </ItemCard>
  );
}
