import { Button } from '../../ui';
import { savedLabel } from './questions-rules';
import { NO_SAVE } from './questions-text';
import type { Question } from './questions-types';
import styles from './questions.module.css';

export interface QuestionFooterProps {
  question: Question | null;
  canGoBack: boolean;
  canGoNext: boolean;
  onBack: () => void;
  onNext: () => void;
  onRecommend: () => void;
}

export function QuestionFooter({ question, canGoBack, canGoNext, onBack, onNext, onRecommend }: QuestionFooterProps) {
  const locked = question?.estado === 'bloqueada' || question?.estado === 'nao_se_aplica';
  return (
    <div className={styles.footerBar}>
      <Button aria-label="Voltar (Alt+←)" disabled={!canGoBack} onClick={onBack}>Voltar</Button>
      {question ? <p role="status" className={styles.saved}>{question.vigente ? savedLabel(question.vigente) : NO_SAVE}</p> : null}
      {question ? (
        <Button variant="success" aria-label="Aceitar a recomendação (R)" disabled={locked} onClick={onRecommend}>Recomendada</Button>
      ) : null}
      <Button variant="primary" aria-label="Próxima (Ctrl+Enter)" disabled={!canGoNext} onClick={onNext}>Próxima</Button>
    </div>
  );
}
