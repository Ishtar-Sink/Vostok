import { cloneElement, useId, useState } from 'react';
import type { TooltipProps } from './tooltip.types';
import styles from './tooltip.module.css';

export type { TooltipProps } from './tooltip.types';

/** Dica que abre no mouse e no foco, fecha com Esc e deixa o ponteiro passar por cima. */
export function Tooltip({ content, children, placement = 'bottom', className, ...rest }: TooltipProps) {
  const id = useId();
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const [dismissed, setDismissed] = useState(false);
  const visible = (hovered || focused) && !dismissed;

  return (
    <span
      {...rest}
      className={[styles.root, styles[placement], className].filter(Boolean).join(' ')}
      onMouseEnter={() => {
        setHovered(true);
        setDismissed(false);
      }}
      onMouseLeave={() => {
        setHovered(false);
      }}
      onFocus={() => {
        setFocused(true);
        setDismissed(false);
      }}
      onBlur={() => {
        setFocused(false);
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape' && visible) setDismissed(true);
      }}
    >
      {visible ? cloneElement(children, { 'aria-describedby': id }) : children}
      {visible ? (
        <span id={id} role="tooltip" className={styles.tip}>
          {content}
        </span>
      ) : null}
    </span>
  );
}
