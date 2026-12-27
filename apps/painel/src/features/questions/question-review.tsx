import { useId, useState } from 'react';
import { onLinkClick } from '../../shared/router';
import { Badge, Button, Callout, Card, CopyButton, DataTable, type Column } from '../../ui';
import { QuestionCounts } from './question-opening';
import { questionHref } from './questions-order';
import { allQuestions, canConclude, kindOf, unresolved } from './questions-rules';
import { CONCLUDE_OFF, CONCLUDED_HINT, CONCLUDED_TITLE, concludedPhrase, KIND_LABEL } from './questions-text';
import type { Question, QuestionsDocument } from './questions-types';
import styles from './questions.module.css';

export interface QuestionReviewProps {
  document: QuestionsDocument;
  onOpen: (id: string) => void;
  onClose: () => void;
}

const NO_CHOICE = '—';

function choiceOf(question: Question): string {
  const reply = question.vigente;
  if (!reply) return NO_CHOICE;
  if (reply.opcao === 'outro') return `Outro: ${reply.texto}`;
  const option = question.opcoes.find((item) => item.id === reply.opcao);
  return option ? `${option.id} · ${option.rotulo}` : reply.opcao;
}

const COLUMNS: Column<Question>[] = [
  { id: 'id', header: 'Nº', cell: (question) => question.id },
  { id: 'titulo', header: 'Pergunta', primary: true, cell: (question) => question.titulo },
  { id: 'escolha', header: 'Escolha', cell: choiceOf },
  { id: 'comentario', header: 'Comentário', cell: (question) => question.vigente?.comentario || NO_CHOICE },
  { id: 'situacao', header: 'Situação', cell: (question) => <Badge tone="neutral">{KIND_LABEL[kindOf(question)]}</Badge> },
];

export function QuestionReview({ document, onOpen, onClose }: QuestionReviewProps) {
  const [concluded, setConcluded] = useState(false);
  const offId = useId();
  const all = allQuestions(document);
  const pending = unresolved(all);
  const ready = canConclude(all);
  const phrase = concludedPhrase(document.escopo);
  return (
    <div className={styles.review}>
      <p className={styles.eyebrow}>Revisão</p>
      <h1 tabIndex={-1} className={styles.heading}>{pending.length === 0 ? 'Todas as perguntas têm resposta' : `Faltam ${pending.length} para decidir`}</h1>
      {pending.length > 0 ? (
        <Callout tone="warning" title="Pendências">
          <ul className={styles.links}>
            {pending.map((question) => (
              <li key={question.id}>
                <a href={questionHref(document.escopo, question.id)} onClick={onLinkClick}>{`${question.id} · ${question.titulo} (${KIND_LABEL[kindOf(question)]})`}</a>
              </li>
            ))}
          </ul>
        </Callout>
      ) : null}
      <Card as="section">
        <h2 className={styles.blockTitle}>Situação das perguntas</h2>
        <QuestionCounts list={all} />
      </Card>
      <DataTable caption="Respostas do refinamento" columns={COLUMNS} rows={all} rowKey={(question) => question.id} onRowActivate={(question) => onOpen(question.id)} />
      {concluded ? (
        <>
          <Callout tone="success" title={CONCLUDED_TITLE}>
            <p>{CONCLUDED_HINT}</p>
            <div className={styles.phrase}>
              <code>{phrase}</code>
              <CopyButton text={phrase} label={`Copiar a frase “${phrase}”`} />
            </div>
          </Callout>
          <div className={styles.actions}>
            <Button onClick={onClose}>Voltar ao Início</Button>
          </div>
        </>
      ) : (
        <div className={styles.actions}>
          <Button variant="primary" disabled={!ready} aria-describedby={ready ? undefined : offId} onClick={() => setConcluded(true)}>
            Concluir o refinamento
          </Button>
          {ready ? null : <p id={offId}>{CONCLUDE_OFF}</p>}
        </div>
      )}
    </div>
  );
}
