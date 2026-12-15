import { useEffect, useRef, useState } from 'react';
import { Toast, ToastRegion } from '../../ui';
import styles from './conference-page.module.css';

const VISIBLE_MS = 6000;

export interface HandoffToastProps {
  text: string;
  onClose: () => void;
}

/** Aviso da troca de tarefa: some sozinho, e espera enquanto o ponteiro ou o foco está nele. */
export function HandoffToast({ text, onClose }: HandoffToastProps) {
  const [held, setHeld] = useState(false);
  const regionRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;

  useEffect(() => {
    if (held) return;
    const timer = setTimeout(() => closeRef.current(), VISIBLE_MS);
    return () => clearTimeout(timer);
  }, [held, text]);

  function dismiss() {
    // o X some com o foco: sem devolvê-lo ao visor, as teclas A, R e S param
    regionRef.current?.closest('section')?.querySelector<HTMLElement>('[tabindex="-1"]')?.focus();
    onClose();
  }

  return (
    <ToastRegion ref={regionRef} className={styles.handoff}>
      <Toast
        tone="info"
        onDismiss={dismiss}
        onMouseEnter={() => setHeld(true)}
        onMouseLeave={() => setHeld(false)}
        onFocus={() => setHeld(true)}
        onBlur={() => setHeld(false)}
      >
        {text}
      </Toast>
    </ToastRegion>
  );
}
