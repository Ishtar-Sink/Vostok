import styles from './verification-summary.module.css';

/** Caixa que ocupa o lugar do bloco que não tem o que buscar, com o motivo. */
export function NotApplicable({ reason }: { reason: string }) {
  return <p className={styles.notApplicable}>{`Não se aplica: ${reason}`}</p>;
}
