import { ChevronRightIcon } from '../ui/icons';
import { onLinkClick } from './router';
import styles from './see-all-link.module.css';

interface SeeAllLinkProps {
  /** Destino da lista inteira. */
  href: string;
  /** Total de itens da lista, mostrado na pílula. */
  count: number;
  /** Ocupa a largura do contêiner, com a seta encostada à direita (barra lateral). */
  block?: boolean;
  className?: string;
}

/** "Ver todas (N)" ao pé de uma lista cortada: botão discreto com a contagem em pílula e a seta. */
export function SeeAllLink({ href, count, block = false, className }: SeeAllLinkProps) {
  const classes = [styles.root, block ? styles.block : '', className].filter(Boolean).join(' ');
  return (
    <a href={href} className={classes} aria-label={`Ver todas (${count})`} onClick={onLinkClick}>
      <span className={styles.label}>Ver todas</span>
      <span className={styles.count} aria-hidden="true">
        {count}
      </span>
      <ChevronRightIcon size={16} className={styles.chevron} />
    </a>
  );
}
