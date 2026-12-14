import { onLinkClick } from '../router';
import styles from './item-page.module.css';

/** Linha do pai da tarefa no cabeçalho: a spec e o título dela. */
export function SpecLine({ spec, title }: { spec: string; title?: string }) {
  return <p className={styles.projectLine}>Spec <a href={`/specs/${spec}`} onClick={onLinkClick}>{spec}</a>{title ? ` · ${title}` : null}</p>;
}
