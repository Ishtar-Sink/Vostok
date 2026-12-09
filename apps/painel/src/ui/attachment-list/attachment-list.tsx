import styles from './attachment-list.module.css';
import type { AttachmentKind, AttachmentListProps } from './attachment-list.types';
import { formatSize } from './format-size';

export type { AttachmentItem, AttachmentKind, AttachmentListProps } from './attachment-list.types';

function KindIcon({ kind }: { kind: AttachmentKind }) {
  return (
    <svg
      width="24"
      height="24"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      aria-hidden="true"
      focusable="false"
    >
      {kind === 'video' ? <path d="M8 5l11 7-11 7z" /> : null}
      {kind === 'image' ? <path d="M4 5h16v14H4zM4 17l5-5 4 4 3-3 4 4" /> : null}
      {kind === 'text' || kind === 'other' ? <path d="M6 3h8l4 4v14H6z" /> : null}
      {kind === 'text' ? <path d="M9 12h6M9 16h6" /> : null}
    </svg>
  );
}

export function AttachmentList({ label, items, onOpen, onRemove, className, ...rest }: AttachmentListProps) {
  if (items.length === 0) return null;
  return (
    <ul {...rest} aria-label={label} className={[styles.root, className].filter(Boolean).join(' ')}>
      {items.map((item) => {
        const preview =
          item.kind === 'image' && item.url ? (
            <img className={styles.thumb} src={item.url} alt="" />
          ) : (
            <span className={styles.icon}>
              <KindIcon kind={item.kind} />
            </span>
          );
        return (
          <li key={item.id} className={styles.item}>
            {onOpen ? (
              <button
                type="button"
                className={styles.open}
                aria-label={`Abrir ${item.name}`}
                onClick={() => onOpen(item.id)}
              >
                {preview}
              </button>
            ) : (
              <span className={styles.open}>{preview}</span>
            )}
            <span className={styles.name} title={item.name}>
              {item.name}
            </span>
            {item.size !== undefined ? <span className={styles.meta}>{formatSize(item.size)}</span> : null}
            {onRemove ? (
              <button
                type="button"
                className={styles.remove}
                aria-label={`Remover ${item.name}`}
                onClick={() => onRemove(item.id)}
              >
                <svg
                  width="12"
                  height="12"
                  viewBox="0 0 16 16"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.5"
                  aria-hidden="true"
                  focusable="false"
                >
                  <path d="M4 4l8 8M12 4l-8 8" />
                </svg>
              </button>
            ) : null}
          </li>
        );
      })}
    </ul>
  );
}
