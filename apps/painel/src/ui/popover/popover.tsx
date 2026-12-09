import { useEffect, useImperativeHandle, useLayoutEffect, useRef, useState } from 'react';
import type { KeyboardEvent as ReactKeyboardEvent } from 'react';
import { createPortal } from 'react-dom';
import type { PopoverProps } from './popover.types';
import styles from './popover.module.css';

export type { PopoverProps, PopoverPlacement } from './popover.types';

const GAP = 8;

interface Position {
  top: number;
  left: number;
}

/** Caixa ancorada que fecha com Esc e clique fora e nunca some sozinha. */
export function Popover({
  open,
  onClose,
  label,
  anchor = null,
  placement = 'bottom-start',
  closeOnOutside = true,
  closeOnScroll = false,
  className,
  style,
  children,
  ref,
  onKeyDown,
  ...rest
}: PopoverProps) {
  const box = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState<Position | null>(null);
  useImperativeHandle(ref, () => box.current as HTMLDivElement, [open]);

  useLayoutEffect(() => {
    if (!open || !anchor) return;
    const rect = anchor.getBoundingClientRect();
    const height = box.current?.offsetHeight ?? 0;
    const width = box.current?.offsetWidth ?? 0;
    const fitsBelow = rect.bottom + GAP + height < window.innerHeight;
    const below = placement.startsWith('top') ? !fitsBelow : fitsBelow;
    const left = placement.endsWith('end') ? rect.right - width : rect.left;
    setPosition({
      top: below ? rect.bottom + GAP : Math.max(GAP, rect.top - GAP - height),
      left: Math.min(Math.max(GAP, left), window.innerWidth - width - GAP),
    });
  }, [open, anchor, placement]);

  useEffect(() => {
    if (!open) return;
    const dismiss = (event: { preventDefault(): void; stopPropagation(): void }) => {
      event.preventDefault();
      event.stopPropagation();
      onClose();
      anchor?.focus();
    };
    const onDown = (event: MouseEvent) => {
      const target = event.target as Node;
      if (closeOnOutside && !box.current?.contains(target) && !anchor?.contains(target)) onClose();
    };
    const onDocumentKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && anchor && !box.current?.contains(event.target as Node)) dismiss(event);
    };
    document.addEventListener('mousedown', onDown);
    document.addEventListener('keydown', onDocumentKey);
    if (closeOnScroll) window.addEventListener('scroll', onClose, { passive: true, once: true });
    return () => {
      document.removeEventListener('mousedown', onDown);
      document.removeEventListener('keydown', onDocumentKey);
      window.removeEventListener('scroll', onClose);
    };
  }, [open, anchor, closeOnOutside, closeOnScroll, onClose]);

  function handleKeyDown(event: ReactKeyboardEvent<HTMLDivElement>) {
    onKeyDown?.(event);
    if (event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    onClose();
    anchor?.focus();
  }

  if (!open) return null;

  const dialog = (
    <div
      {...rest}
      ref={box}
      role="dialog"
      aria-modal="false"
      aria-label={label}
      className={[styles.root, anchor ? styles.fixed : styles.inline, className].filter(Boolean).join(' ')}
      style={anchor ? { ...(position ?? { visibility: 'hidden' }), ...style } : style}
      onKeyDown={handleKeyDown}
    >
      {children}
    </div>
  );
  return anchor ? createPortal(dialog, document.body) : dialog;
}
