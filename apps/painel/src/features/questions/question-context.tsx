import type { ReactNode } from 'react';
import { Markdown } from '../../shared/markdown';
import { Callout, Card, CodeCompare } from '../../ui';
import type { Question } from './questions-types';
import styles from './questions.module.css';

function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.block}>
      <h2 className={styles.blockTitle}>{title}</h2>
      {children}
    </section>
  );
}

function recommendationTitle(question: Question): string {
  const option = question.opcoes.find((item) => item.id === question.recomendada);
  return `Recomendação: ${question.recomendada}${option ? ` · ${option.rotulo}` : ''}`;
}

/** O que o usuário precisa ler antes de escolher; as opções entram entre "Hoje" e a recomendação. */
export function QuestionContext({ question, children }: { question: Question; children: ReactNode }) {
  const { codigo } = question;
  return (
    <>
      {question.decide ? (
        <Block title="O que se decide">
          <Markdown source={question.decide} />
        </Block>
      ) : null}
      {question.hoje || question.spec_preve ? (
        <div className={styles.compare}>
          {question.hoje ? (
            <Card as="section">
              <h2 className={styles.blockTitle}>Hoje</h2>
              <Markdown source={question.hoje} />
            </Card>
          ) : null}
          {question.spec_preve ? (
            <Card as="section">
              <h2 className={styles.blockTitle}>O que a spec prevê</h2>
              <Markdown source={question.spec_preve} />
            </Card>
          ) : null}
        </div>
      ) : null}
      {children}
      {question.porque ? (
        <Callout tone="success" title={recommendationTitle(question)}>
          <p>{question.porque}</p>
        </Callout>
      ) : null}
      {question.sugerido_em ? (
        <Block title="Já sugerido em…">
          <p>{question.sugerido_em}</p>
        </Block>
      ) : null}
      {codigo ? (
        <CodeCompare
          before={{ code: codigo.antes, label: 'Antes', language: codigo.linguagem }}
          after={{ code: codigo.depois, label: 'Depois', language: codigo.linguagem }}
        />
      ) : null}
      {question.exemplo ? (
        <Block title="Exemplo">
          <Markdown source={question.exemplo} />
        </Block>
      ) : null}
    </>
  );
}
