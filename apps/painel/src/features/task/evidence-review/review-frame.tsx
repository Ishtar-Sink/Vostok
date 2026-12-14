import { useId } from 'react';
import type { HTMLAttributes, KeyboardEvent, ReactNode, Ref } from 'react';
import { CloseIcon, IconButton, PaneTabs } from '../../../ui';
import type { SplitDialogPane } from '../../../ui/split-dialog/split-dialog';
import styles from './review-frame.module.css';

const SIDE_LABEL = 'Explicação';
const MAIN_LABEL = 'Evidência';
const CLOSE_LABEL = 'Fechar (Esc)';

export interface ReviewFrameProps {
  title: string;
  eyebrow?: ReactNode;
  status?: ReactNode;
  side: ReactNode;
  main: ReactNode;
  footer: ReactNode;
  pane: SplitDialogPane;
  onPaneChange: (pane: SplitDialogPane) => void;
  onClose: () => void;
  onKeyDown?: (event: KeyboardEvent<HTMLDivElement>) => void;
  rootRef?: Ref<HTMLDivElement>;
  rootProps?: HTMLAttributes<HTMLDivElement>;
}

/** Quadro da conferência em dois painéis, sem o elemento `dialog`: quem o usa decide a camada. */
export function ReviewFrame({
  title,
  eyebrow,
  status,
  side,
  main,
  footer,
  pane,
  onPaneChange,
  onClose,
  onKeyDown,
  rootRef,
  rootProps,
}: ReviewFrameProps) {
  const base = useId();

  function onKeys(event: KeyboardEvent<HTMLDivElement>) {
    onKeyDown?.(event);
    if (event.defaultPrevented) return;
    if (event.key !== 'Escape') return;
    event.preventDefault();
    onClose();
  }

  return (
    <div {...rootProps} ref={rootRef} className={styles.root} onKeyDown={onKeys}>
      <div className={styles.frame}>
        <header className={styles.head}>
          {eyebrow ? <span className={styles.eyebrow}>{eyebrow}</span> : null}
          <h2 className={styles.title}>{title}</h2>
          {status ? <span className={styles.status}>{status}</span> : null}
          <IconButton aria-label={CLOSE_LABEL} title={CLOSE_LABEL} variant="secondary" icon={<CloseIcon />} onClick={onClose} />
        </header>
        <div className={styles.tabsArea}>
          <PaneTabs
            label="Partes da conferência"
            tabs={[
              { id: 'side', label: SIDE_LABEL, controls: `${base}-side` },
              { id: 'main', label: MAIN_LABEL, controls: `${base}-main` },
            ]}
            value={pane}
            onChange={(id) => onPaneChange(id as SplitDialogPane)}
          />
        </div>
        <div className={styles.split} data-pane={pane} data-split-body="">
          <section id={`${base}-side`} aria-label={SIDE_LABEL} className={styles.side}>
            {side}
          </section>
          <section id={`${base}-main`} aria-label={MAIN_LABEL} className={styles.main}>
            {main}
          </section>
        </div>
        <footer className={styles.footer}>{footer}</footer>
      </div>
    </div>
  );
}
