import { useId } from 'react';
import { onLinkClick } from '../shared/router';
import styles from './layout.module.css';

const MARK_SIZE = 32;

/** O logo em órbita do Vostok, na cor da marca do projeto. */
export function VostokMark() {
  const gradient = useId();
  return (
    <svg className={styles.brandMark} width={MARK_SIZE} height={MARK_SIZE} viewBox="0 0 32 32" aria-hidden="true" focusable="false">
      <defs>
        <linearGradient id={gradient} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="var(--brand-from, var(--primary))" />
          <stop offset="1" stopColor="var(--brand-to, var(--accent-fill))" />
        </linearGradient>
      </defs>
      <ellipse cx="16" cy="16" rx="13" ry="6" fill="none" stroke={`url(#${gradient})`} strokeWidth="2" transform="rotate(-25 16 16)" />
      <circle cx="16" cy="16" r="6" fill={`url(#${gradient})`} />
      <circle cx="28.7" cy="10.1" r="2.6" fill="var(--accent-fill)" />
    </svg>
  );
}

/** A marca da barra lateral: logo, "Vostok" e o nome do projeto. */
export function Brand({ name, icon }: { name: string; icon: string }) {
  return (
    <a href="/" onClick={onLinkClick} className={styles.brand}>
      {icon ? <img src={icon} alt="" className={styles.brandMark} /> : <VostokMark />}
      <span className={styles.brandName}>
        Vostok
        <span className={styles.brandSub}>{name}</span>
      </span>
    </a>
  );
}
