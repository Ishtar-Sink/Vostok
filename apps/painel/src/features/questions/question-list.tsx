import { SegmentedField, StepList } from '../../ui';
import type { StepGroup, StepState } from '../../ui/step-list/step-list.types';
import { groupsOf } from './questions-order';
import { allQuestions, canConclude, countByKind, kindOf, type QuestionFilter, type QuestionKind } from './questions-rules';
import { FILTER_LABEL, KIND_LABEL } from './questions-text';
import type { QuestionsDocument } from './questions-types';
import styles from './questions.module.css';

const STATE_OF: Record<QuestionKind, StepState> = {
  recomendada: 'done',
  outra: 'done',
  outro: 'done',
  pendente: 'pending',
  bloqueada: 'blocked',
  nao_se_aplica: 'skipped',
  rever: 'attention',
};

const FILTER_OPTIONS = (Object.keys(FILTER_LABEL) as QuestionFilter[]).map((value) => ({ value, label: FILTER_LABEL[value] }));
export const REVIEW_ID = 'revisao';

export interface QuestionListProps {
  document: QuestionsDocument;
  view: string | null;
  filter: QuestionFilter;
  onFilter: (filter: QuestionFilter) => void;
  onSelect: (id: string) => void;
}

function groupsFor(document: QuestionsDocument, filter: QuestionFilter): StepGroup[] {
  const groups: StepGroup[] = groupsOf(document, filter).map((group) => ({
    id: group.key,
    label: group.label,
    items: group.items.map((question) => {
      const kind = kindOf(question);
      return { id: question.id, label: `${question.id} · ${question.titulo}`, meta: KIND_LABEL[kind], stateLabel: KIND_LABEL[kind], state: STATE_OF[kind] };
    }),
  }));
  const ready = canConclude(allQuestions(document));
  groups.push({
    id: 'fechamento',
    label: 'Fechamento',
    items: [{ id: REVIEW_ID, label: 'Revisão e saída', state: ready ? 'done' : 'attention', stateLabel: ready ? 'Pode concluir' : 'Há pendências' }],
  });
  return groups;
}

export function QuestionList({ document, view, filter, onFilter, onSelect }: QuestionListProps) {
  const counts = countByKind(allQuestions(document));
  const answered = counts.recomendada + counts.outra + counts.outro;
  const total = allQuestions(document).length - counts.nao_se_aplica;
  return (
    <StepList
      label="Lista de perguntas"
      groups={groupsFor(document, filter)}
      current={view ?? 'abertura'}
      onSelect={onSelect}
      header={
        <div className={styles.listHeader}>
          <p className={styles.progress}>{`${answered} de ${total} respondidas`}</p>
          <SegmentedField label="Filtrar perguntas" options={FILTER_OPTIONS} value={filter} onChange={(value) => onFilter(value as QuestionFilter)} />
        </div>
      }
    />
  );
}
