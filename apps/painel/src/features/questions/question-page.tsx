import { useEffect, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { createPortal } from 'react-dom';
import { navigate } from '../../shared/router';
import { Badge, EmptyState, ErrorState, LoadingState } from '../../ui';
import type { SplitDialogPane } from '../../ui/split-dialog/split-dialog';
import frameStyles from '../task/evidence-review/review-frame.module.css';
import { ReviewFrame } from '../task/evidence-review/review-frame';
import { isTextTarget, useQuestionKeys, type QuestionKeyAction } from './question-keys';
import { QuestionFooter } from './question-footer';
import { QuestionForm } from './question-form';
import { QuestionList, REVIEW_ID } from './question-list';
import { QuestionOpening } from './question-opening';
import { QuestionReview } from './question-review';
import { useQuestions } from './questions-api';
import { firstOpen, neighbor, orderOf, questionHref } from './questions-order';
import type { QuestionFilter } from './questions-rules';
import { NOT_FOUND_TITLE, notFoundText, QUESTION_NOT_FOUND } from './questions-text';
import type { Question, QuestionsDocument } from './questions-types';
import { useAnswerFlow } from './use-answer-flow';
import styles from './questions.module.css';

const FRAME_LABELS = { tabs: 'Partes do refinamento', side: 'Perguntas', main: 'Pergunta', close: 'Sair do refinamento (Esc)' };

export interface QuestionsPageProps {
  scope: string;
  view: string | null;
  version: number;
}

interface Step {
  back: string | null;
  next: string | null;
}

/** De onde se volta e para onde se avança: abertura, perguntas na ordem da lista e revisão. */
function stepsOf(order: Question[], view: string | null): Step {
  if (view === REVIEW_ID) return { back: order[order.length - 1]?.id ?? null, next: null };
  if (view === null) return { back: null, next: firstOpen(order)?.id ?? REVIEW_ID };
  const index = order.findIndex((question) => question.id === view);
  return { back: neighbor(order, view, -1)?.id ?? (index === 0 ? '' : null), next: neighbor(order, view, 1)?.id ?? REVIEW_ID };
}

function statusOf(order: Question[], view: string | null): string {
  if (view === null) return 'Abertura';
  if (view === REVIEW_ID) return 'Revisão';
  return `${order.findIndex((question) => question.id === view) + 1} de ${order.length}`;
}

interface ReadyProps {
  scope: string;
  view: string | null;
  document: QuestionsDocument;
  replace: (document: QuestionsDocument) => void;
  reload: () => Promise<void>;
}

function QuestionsJourney({ scope, view, document, replace, reload }: ReadyProps) {
  const [pane, setPane] = useState<SplitDialogPane>('main');
  const [filter, setFilter] = useState<QuestionFilter>('todas');
  const scroll = useRef<HTMLDivElement>(null);
  const flow = useAnswerFlow({ scope, replace, reload });
  const order = orderOf(document);
  const current = order.find((question) => question.id === view) ?? null;
  const open = (id: string | null) => navigate(questionHref(scope, id ?? undefined));
  const steps = stepsOf(order, view);

  useEffect(() => {
    setPane('main');
    setFilter('todas');
    scroll.current?.scrollTo?.(0, 0);
    scroll.current?.querySelector<HTMLElement>('h1')?.focus();
  }, [view]);

  function go(target: string | null) {
    if (target !== null) open(target === '' ? null : target);
  }

  function act(action: QuestionKeyAction) {
    if (!current) return;
    if (action.type === 'option') {
      const option = current.opcoes[action.index];
      if (option) flow.submit(current, { opcao: option.id });
    } else if (action.type === 'other') {
      if (current.estado !== 'bloqueada' && current.estado !== 'nao_se_aplica') flow.patchDraft(current.id, { otherMode: true });
    } else if (action.type === 'recommended') {
      flow.submit(current, { recomendada: true });
    } else go(action.type === 'next' ? steps.next : steps.back);
  }

  useQuestionKeys(act, current !== null && !flow.saving);

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== 'Escape' || !isTextTarget(event.target)) return;
    event.preventDefault();
    (event.target as HTMLElement).blur();
    // sem foco dentro da tela, o próximo Esc não chegaria ao quadro e não fecharia
    scroll.current?.querySelector<HTMLElement>('h1')?.focus();
  }

  const draft = current ? (flow.drafts[current.id] ?? {}) : {};

  function body() {
    if (view === null) return <QuestionOpening document={document} onStart={open} onReview={() => open(REVIEW_ID)} />;
    if (view === REVIEW_ID) return <QuestionReview document={document} onOpen={open} onClose={() => navigate('/')} />;
    if (!current) return <EmptyState className={styles.state} title={QUESTION_NOT_FOUND} description={`Não há a pergunta ${view} em ${scope}.`} />;
    return (
      <QuestionForm
        question={current}
        document={document}
        draft={draft}
        saving={flow.saving}
        notice={flow.notice}
        onChoose={(optionId) => flow.submit(current, { opcao: optionId })}
        onOtherMode={() => flow.patchDraft(current.id, { otherMode: true })}
        onOtherText={(text) => flow.patchDraft(current.id, { other: text, otherError: false })}
        onComment={(text) => flow.patchDraft(current.id, { comment: text })}
        onSaveOther={() => flow.submit(current, { outro: draft.other ?? '' })}
        onSaveComment={() => flow.saveComment(current)}
      />
    );
  }

  const hasQuestions = order.length > 0;
  return (
    <ReviewFrame
      title={`Refinamento · ${scope}`}
      labels={FRAME_LABELS}
      status={<Badge tone="neutral">{statusOf(order, view)}</Badge>}
      pane={pane}
      onPaneChange={setPane}
      onClose={() => navigate('/')}
      onKeyDown={onKeyDown}
      side={<QuestionList document={document} view={view} filter={filter} onFilter={setFilter} onSelect={open} />}
      main={
        <div className={styles.host}>
          <div ref={scroll} className={styles.scroll}>{body()}</div>
        </div>
      }
      footer={
        hasQuestions ? (
          <QuestionFooter
            question={current}
            canGoBack={steps.back !== null}
            canGoNext={steps.next !== null}
            onBack={() => go(steps.back)}
            onNext={() => go(steps.next)}
            onRecommend={() => current && flow.submit(current, { recomendada: true })}
          />
        ) : null
      }
    />
  );
}

/** A tela `/refinar/<ESCOPO>`: uma pergunta por tela, a lista ao lado e a revisão no fim. */
export function QuestionsPage({ scope, view, version }: QuestionsPageProps) {
  const questions = useQuestions(scope, version);

  function body() {
    if (questions.state === 'loading') return <LoadingState className={styles.state} label="Carregando as perguntas" />;
    if (questions.state === 'notfound') return <EmptyState className={styles.state} title={NOT_FOUND_TITLE} description={notFoundText(scope)} />;
    if (questions.state === 'error' || !questions.document) return <ErrorState className={styles.state} description={questions.message} onRetry={() => void questions.reload()} />;
    return <QuestionsJourney scope={scope} view={view} document={questions.document} replace={questions.replace} reload={questions.reload} />;
  }

  return createPortal(
    <section aria-label="Refinamento de perguntas" className={frameStyles.overlay}>
      {body()}
    </section>,
    document.body,
  );
}
