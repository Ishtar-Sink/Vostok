import { onLinkClick } from '../router';
import styles from './item-page.module.css';

/** Linha do pai da tarefa no cabeçalho: a spec e o título dela. */
export function SpecLine({ spec, title }: { spec: string; title?: string }) {
  return <p className={styles.projectLine}>Spec <a href={`/specs/${spec}`} onClick={onLinkClick}>{spec}</a>{title ? ` · ${title}` : null}</p>;
}

/** Linha do pai da subtarefa no cabeçalho: a tarefa e o título dela. */
export function TaskLine({ task, href, title }: { task: string; href: string; title?: string }) {
  return <p className={styles.projectLine}>Tarefa <a href={href} onClick={onLinkClick}>{task}</a>{title ? ` · ${title}` : null}</p>;
}

const EMPTY = ['null', '-'];

/** Linha da avulsa promovida: a spec que nasceu dela. */
export function PromotedLine({ spec }: { spec?: string }) {
  if (!spec || EMPTY.includes(spec)) return null;
  return <p className={styles.projectLine}>Promovida para <a href={`/specs/${spec}`} onClick={onLinkClick}>{spec}</a></p>;
}
