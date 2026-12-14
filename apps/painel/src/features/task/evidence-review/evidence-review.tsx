import { useEffect, useRef } from 'react';
import { createPortal } from 'react-dom';
import { ReviewViewer, type ReviewViewerProps } from './review-viewer';
import frameStyles from './review-frame.module.css';

export type EvidenceReviewProps = Omit<ReviewViewerProps, 'rootProps'>;

/** Escopo da tarefa: o visor numa camada de tela cheia no body (a `.page` tem contenção e prenderia o fixed), que devolve o foco ao fechar. */
export function EvidenceReview(props: EvidenceReviewProps) {
  const layer = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const trigger = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    layer.current?.querySelector<HTMLElement>('[role=tab], button')?.focus();
    return () => trigger?.focus();
  }, []);

  return createPortal(
    <div ref={layer} className={frameStyles.overlay}>
      <ReviewViewer {...props} rootProps={{ role: 'dialog', 'aria-modal': true, 'aria-label': props.current.title }} />
    </div>,
    document.body,
  );
}
