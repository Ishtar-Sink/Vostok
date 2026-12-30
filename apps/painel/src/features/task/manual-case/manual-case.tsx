import type { ReactNode } from 'react';
import { Callout, ErrorState, LoadingState } from '../../../ui';
import type { ExpectedBlocksProps } from '../evidence-review/decision-panel';
import type { Stage } from './manual-api';
import { ManualAttachments } from './manual-attachments';
import styles from './manual-case.module.css';
import { ManualScript } from './manual-script';
import type { CaseAnswersState } from './use-case-answers';
import { canChangeCase, isBeforeStart, type ManualCaseState } from './use-manual-case';

export interface ManualCaseProps extends ExpectedBlocksProps {
  state: ManualCaseState;
  answers: CaseAnswersState;
  /** Os itens do Antes recebem marca. */
  beforeEditable: boolean;
  taskStatus: string;
  archived: boolean;
  /** O arquivo do lugar antigo, que a tarefa arquivada ainda mostra. */
  oldFile: ReactNode;
}

function Attachments({ entry, state, taskStatus, archived, oldFile }: ManualCaseProps) {
  if (archived) {
    return entry.file ? <>{oldFile}</> : <p className={styles.note}>Os anexos deste teste não aparecem na tarefa arquivada.</p>;
  }
  const failure = state.failure ? <ErrorState title="Não foi possível ler os anexos" description={state.failure} onRetry={state.retry} /> : null;
  if (!state.progress) return failure ?? <LoadingState label="Carregando os anexos" />;
  const hasBefore = Boolean(entry.notes.before?.length);
  const firstStage: Stage = hasBefore && isBeforeStart(taskStatus) ? 'antes' : 'depois';
  return (
    <>
      {failure}
      <ManualAttachments
        key={entry.id}
        progress={state.progress}
        state={state}
        hasBefore={hasBefore}
        firstStage={firstStage}
        editable={canChangeCase(entry, taskStatus, archived)}
      />
    </>
  );
}

/** Teste manual inteiro numa rolagem só: o roteiro em cima e os anexos embaixo. */
export function ManualCase(props: ManualCaseProps) {
  const { entry, marks, editable, onMark, state, answers, beforeEditable } = props;
  return (
    <div className={styles.root}>
      <ManualScript
        key={entry.id}
        entry={entry}
        marks={marks}
        editable={editable}
        onMark={onMark}
        answers={answers}
        beforeEditable={beforeEditable}
        missingBefore={state.progress?.motivo_sem_antes ?? ''}
      />
      {state.notices.map((notice) => (
        <Callout key={notice} tone="info">
          {notice}
        </Callout>
      ))}
      <Attachments {...props} />
    </div>
  );
}
