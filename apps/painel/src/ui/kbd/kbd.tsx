import styles from './kbd.module.css';
import type { KbdProps } from './kbd.types';

export function Kbd({ className, ...rest }: KbdProps) {
  return <kbd {...rest} className={[styles.root, className].filter(Boolean).join(' ')} />;
}
