import { useEffect, useId, useRef } from 'react';
import { Badge, Button, Kbd, TextAreaField } from '../../ui';
import { OTHER_ERROR } from './questions-text';
import type { Question } from './questions-types';
import { otherOf, type Draft } from './use-answer-flow';
import styles from './questions.module.css';

export interface QuestionOptionsProps {
  question: Question;
  disabled: boolean;
  draft: Draft;
  onChoose: (optionId: string) => void;
  onOtherMode: () => void;
  onOtherText: (text: string) => void;
  onSaveOther: () => void;
}

const OTHER_HINT = 'Nenhuma opção serve: escreva a sua resposta.';

interface OptionCardProps {
  id: string;
  shortcut: string;
  title: string;
  detail: string;
  recommended?: boolean;
  chosen: boolean;
  disabled: boolean;
  onClick: () => void;
}

function OptionCard({ id, shortcut, title, detail, recommended = false, chosen, disabled, onClick }: OptionCardProps) {
  return (
    <Button block className={styles.choice} aria-pressed={chosen} aria-labelledby={`${id}-titulo`} aria-describedby={`${id}-detalhe`} disabled={disabled} icon={<Kbd>{shortcut}</Kbd>} onClick={onClick}>
      <span className={styles.choiceBody}>
        <span id={`${id}-titulo`} className={styles.choiceTitle}>
          <span>{title}</span>
          {recommended ? <> <Badge tone="success">Recomendada</Badge></> : null}
        </span>
        <span id={`${id}-detalhe`} className={styles.consequence}>{detail}</span>
      </span>
    </Button>
  );
}

export function QuestionOptions({ question, disabled, draft, onChoose, onOtherMode, onOtherText, onSaveOther }: QuestionOptionsProps) {
  const base = useId();
  const field = useRef<HTMLTextAreaElement>(null);
  const showOther = draft.otherMode === true || question.vigente?.opcao === 'outro';
  const otherOpen = draft.otherMode === true;

  useEffect(() => {
    if (otherOpen) field.current?.focus();
  }, [otherOpen]);

  const chosenId = question.vigente?.opcao;

  return (
    <ul aria-label="Opções" className={styles.options}>
      {question.opcoes.map((option, index) => (
        <li key={option.id} className={styles.option}>
          <OptionCard
            id={`${base}-${option.id}`}
            shortcut={String(index + 1)}
            title={`${option.id} · ${option.rotulo}`}
            detail={option.consequencia}
            recommended={option.id === question.recomendada}
            chosen={chosenId === option.id}
            disabled={disabled}
            onClick={() => onChoose(option.id)}
          />
        </li>
      ))}
      <li className={styles.option}>
        <OptionCard id={`${base}-outro`} shortcut="0" title="Outro" detail={OTHER_HINT} chosen={chosenId === 'outro'} disabled={disabled} onClick={onOtherMode} />
        {showOther ? (
          <>
            <TextAreaField
              ref={field}
              label="Sua resposta (obrigatória)"
              autoResize
              value={otherOf(question, draft)}
              error={draft.otherError ? OTHER_ERROR : undefined}
              disabled={disabled}
              onChange={(event) => onOtherText(event.target.value)}
            />
            <div className={styles.actions}>
              <Button variant="primary" disabled={disabled} onClick={onSaveOther}>Salvar Outro</Button>
            </div>
          </>
        ) : null}
      </li>
    </ul>
  );
}
