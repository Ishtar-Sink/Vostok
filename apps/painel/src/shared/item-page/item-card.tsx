import { useId, type ReactNode } from 'react';
import { Card } from '../../ui/card/card';
import styles from './item-page.module.css';

/** Superfície do conteúdo da aba: um cartão com as seções empilhadas, como no protótipo. */
export function ItemCard({ children }: { children: ReactNode }) {
  return <Card className={styles.itemCard}>{children}</Card>;
}

interface ItemCardSectionProps {
  title: string;
  /** Texto curto e apagado ao lado do título. */
  hint?: string;
  /** Ações no fim da linha do título. */
  actions?: ReactNode;
  /** Id do título, para âncoras; sem ele, um id gerado. */
  headingId?: string;
  className?: string;
  children: ReactNode;
}

/** Seção do cartão: título numa faixa própria e o corpo com espaço interno. */
export function ItemCardSection({ title, hint, actions, headingId, className, children }: ItemCardSectionProps) {
  const generated = useId();
  const id = headingId ?? generated;
  return (
    <section aria-labelledby={id} className={[styles.section, className].filter(Boolean).join(' ')}>
      <div className={styles.sectionHead}>
        <h2 id={id} className={styles.sectionTitle}>{title}</h2>
        {hint ? <span className={styles.sectionHint}>{hint}</span> : null}
        {actions ? <span className={styles.sectionActions}>{actions}</span> : null}
      </div>
      <div className={styles.sectionBody}>{children}</div>
    </section>
  );
}

/** Pares de rótulo e valor em grade, dentro de uma seção. */
export function FactGrid({ facts }: { facts: readonly ([string, ReactNode] | null | false)[] }) {
  return (
    <dl className={styles.kv}>
      {facts.filter((fact): fact is [string, ReactNode] => Boolean(fact)).map(([label, value]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>{value === '' || value === null || value === undefined ? '—' : value}</dd>
        </div>
      ))}
    </dl>
  );
}
