import { onLinkClick } from '../../shared/router';
import { Callout, LockIcon } from '../../ui';
import { questionHref } from './questions-order';
import { allQuestions } from './questions-rules';
import { blockedLink, blockedTitle, inheritedText, NA_KEPT, NA_TEXT, NA_TITLE, reverText, reverTitle, sharedText } from './questions-text';
import type { Question, QuestionsDocument } from './questions-types';

export interface QuestionDependencyProps {
  question: Question;
  document: QuestionsDocument;
}

function originOf(question: Question, document: QuestionsDocument): string | null {
  if (!question.depende) return null;
  const inherited = document.herdadas.some((item) => item.id === question.id);
  const id = inherited ? `${question.escopo}/${question.depende.pergunta}` : question.depende.pergunta;
  return allQuestions(document).some((item) => item.id === id) ? id : null;
}

function Blocked({ question, document }: QuestionDependencyProps) {
  const origin = originOf(question, document);
  const waiting = question.depende?.pergunta ?? '';
  return (
    <Callout tone="warning" icon={<LockIcon />} title={blockedTitle(question.motivo)} action={origin ? <a href={questionHref(document.escopo, origin)} onClick={onLinkClick}>{blockedLink(waiting)}</a> : undefined}>
      {origin ? null : <p>{`Responda a ${waiting} no escopo do projeto.`}</p>}
    </Callout>
  );
}

function Rever({ question }: { question: Question }) {
  const old = question.opcoes.find((option) => option.id === question.vigente?.opcao);
  const label = old ? old.rotulo : (question.vigente?.texto ?? '');
  return (
    <Callout tone="warning" title={reverTitle(question.motivo)}>
      <p>{reverText(label)}</p>
    </Callout>
  );
}

function Skipped({ question }: { question: Question }) {
  return (
    <Callout tone="neutral" title={NA_TITLE}>
      <p>{`${question.motivo}. ${NA_TEXT}${question.vigente ? ` ${NA_KEPT}` : ''}`}</p>
    </Callout>
  );
}

/** Os avisos de dependência, de pergunta compartilhada e de pergunta herdada de um projeto. */
export function QuestionDependency({ question, document }: QuestionDependencyProps) {
  const inherited = document.herdadas.some((item) => item.id === question.id);
  return (
    <>
      {question.estado === 'bloqueada' ? <Blocked question={question} document={document} /> : null}
      {question.estado === 'nao_se_aplica' ? <Skipped question={question} /> : null}
      {question.estado === 'rever' ? <Rever question={question} /> : null}
      {question.specs && question.specs.length > 1 ? (
        <Callout tone="accent">
          <p>{sharedText(question.specs)}</p>
        </Callout>
      ) : null}
      {inherited ? (
        <Callout tone="info">
          <p>{inheritedText(question.escopo)}</p>
        </Callout>
      ) : null}
    </>
  );
}
