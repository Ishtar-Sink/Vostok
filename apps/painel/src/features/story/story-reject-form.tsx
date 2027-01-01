import type { StoryTask } from '../../shared/story-api';
import { Button } from '../../ui/button/button';
import { Checkbox } from '../../ui/checkbox/checkbox';
import { TextAreaField } from '../../ui/text-area-field/text-area-field';
import { withoutCodeMarks } from './story-map';
import styles from './story-page.module.css';

export interface RejectDraft {
  reason: string;
  tasks: string[];
}

export interface StoryRejectFormProps {
  /** As tarefas concluídas da história, as únicas que podem ser reabertas. */
  tasks: StoryTask[];
  draft: RejectDraft;
  canSend: boolean;
  sending: boolean;
  error: string;
  onChange: (draft: RejectDraft) => void;
  onSend: () => void;
  onClose: () => void;
}

const INCOMPLETE = 'Escreva o motivo e marque ao menos uma tarefa.';
const CLOSED = 'A história não está mais pronta para o aceite, e a recusa não pode ser enviada.';
const ROWS = 3;

/** As tarefas marcadas que ainda podem ser reabertas, na ordem da história. */
export const chosenTasks = (tasks: StoryTask[], draft: RejectDraft): string[] =>
  tasks.map(({ id }) => id).filter((id) => draft.tasks.includes(id));

function hintOf(canSend: boolean, complete: boolean): string {
  if (!canSend) return CLOSED;
  return complete ? '' : INCOMPLETE;
}

/** Motivo e tarefas a reabrir; o texto fica com quem chama, para sobreviver a uma falha. */
export function StoryRejectForm({ tasks, draft, canSend, sending, error, onChange, onSend, onClose }: StoryRejectFormProps) {
  const complete = draft.reason.trim() !== '' && chosenTasks(tasks, draft).length > 0;
  const hint = hintOf(canSend, complete);
  const toggle = (id: string) => {
    const marked = draft.tasks.includes(id) ? draft.tasks.filter((task) => task !== id) : [...draft.tasks, id];
    onChange({ ...draft, tasks: marked });
  };
  return (
    <div role="group" aria-label="Recusar a história" className={styles.form}>
      <TextAreaField label="Motivo" rows={ROWS} value={draft.reason} onChange={(event) => onChange({ ...draft, reason: event.target.value })} />
      <div role="group" aria-label="Tarefas a reabrir" className={styles.choices}>
        <p className={styles.choicesTitle}>Tarefas a reabrir</p>
        {tasks.map(({ id, title }) => (
          <Checkbox key={id} label={`${id} · ${withoutCodeMarks(title)}`} checked={draft.tasks.includes(id)} onChange={() => toggle(id)} />
        ))}
      </div>
      {error ? <p role="alert" className={styles.error}>{error}</p> : null}
      {hint ? <p className={styles.muted}>{hint}</p> : null}
      <div className={styles.actions}>
        {canSend ? <Button variant="danger" disabled={!complete} loading={sending} onClick={onSend}>Enviar recusa</Button> : null}
        <Button variant="ghost" disabled={sending} onClick={onClose}>Fechar</Button>
      </div>
    </div>
  );
}
