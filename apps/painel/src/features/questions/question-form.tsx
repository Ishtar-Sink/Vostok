import { Badge, Callout, TextAreaField, Button, type BadgeTone } from '../../ui';
import { QuestionContext } from './question-context';
import { QuestionDependency } from './question-dependency';
import { QuestionOptions } from './question-options';
import { kindOf, type QuestionKind } from './questions-rules';
import { KIND_LABEL } from './questions-text';
import type { Question, QuestionsDocument } from './questions-types';
import { commentOf, type Draft, type Notice } from './use-answer-flow';
import styles from './questions.module.css';

const KIND_TONE: Record<QuestionKind, BadgeTone> = {
  recomendada: 'success',
  outra: 'accent',
  outro: 'primary',
  pendente: 'neutral',
  bloqueada: 'warning',
  nao_se_aplica: 'neutral',
  rever: 'warning',
};

export interface QuestionFormProps {
  question: Question;
  document: QuestionsDocument;
  draft: Draft;
  saving: boolean;
  notice: Notice | null;
  onChoose: (optionId: string) => void;
  onOtherMode: () => void;
  onOtherText: (text: string) => void;
  onComment: (text: string) => void;
  onSaveOther: () => void;
  onSaveComment: () => void;
}

export function QuestionForm({ question, document, draft, saving, notice, onChoose, onOtherMode, onOtherText, onComment, onSaveOther, onSaveComment }: QuestionFormProps) {
  const kind = kindOf(question);
  const locked = question.estado === 'bloqueada' || question.estado === 'nao_se_aplica';
  const comment = commentOf(question, draft);
  const changed = question.estado === 'respondida' && comment !== (question.vigente?.comentario ?? '');
  return (
    <article className={styles.form}>
      <p className={styles.eyebrow}>
        {`Pergunta ${question.id}`}
        <Badge tone={KIND_TONE[kind]}>{KIND_LABEL[kind]}</Badge>
      </p>
      <h1 tabIndex={-1} className={`${styles.heading} ${question.estado === 'nao_se_aplica' ? styles.struck : ''}`}>
        {question.titulo}
      </h1>
      <QuestionDependency question={question} document={document} />
      <QuestionContext question={question}>
        <QuestionOptions question={question} disabled={saving || locked} draft={draft} onChoose={onChoose} onOtherMode={onOtherMode} onOtherText={onOtherText} onSaveOther={onSaveOther} />
      </QuestionContext>
      <TextAreaField label="Comentário (opcional)" autoResize value={comment} onChange={(event) => onComment(event.target.value)} />
      {changed ? (
        <div className={styles.actions}>
          <Button disabled={saving} onClick={onSaveComment}>Salvar comentário</Button>
        </div>
      ) : null}
      {notice ? (
        <Callout tone="danger" role={notice.alert ? 'alert' : undefined} live={notice.alert ? 'off' : 'polite'}>
          <p>{notice.text}</p>
        </Callout>
      ) : null}
    </article>
  );
}
