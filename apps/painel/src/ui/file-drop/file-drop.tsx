import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { formatSize } from '../attachment-list/format-size';
import styles from './file-drop.module.css';
import type { FileDropProps } from './file-drop.types';

export type { FileDropProps } from './file-drop.types';

function matchesAccept(file: File, accept?: string): boolean {
  if (!accept) return true;
  const name = file.name.toLowerCase();
  return accept
    .split(',')
    .map((part) => part.trim().toLowerCase())
    .filter(Boolean)
    .some((part) => {
      if (part.startsWith('.')) return name.endsWith(part);
      if (part.endsWith('/*')) return file.type.startsWith(part.slice(0, -1));
      return file.type === part;
    });
}

function sortFiles(files: File[], accept: string | undefined, maxSize: number | undefined) {
  const accepted: File[] = [];
  const messages: string[] = [];
  for (const file of files) {
    if (!matchesAccept(file, accept)) {
      messages.push(`${file.name} não é um tipo aceito`);
    } else if (maxSize !== undefined && file.size > maxSize) {
      messages.push(`${file.name} passa do limite de ${formatSize(maxSize)}`);
    } else {
      accepted.push(file);
    }
  }
  return { accepted, messages };
}

export function FileDrop({
  label,
  accept,
  multiple = false,
  maxSize,
  onFiles,
  paste = false,
  help,
  error,
  className,
  ...rest
}: FileDropProps) {
  const generated = useId();
  const helpId = `${generated}-help`;
  const errorId = `${generated}-error`;
  const inputRef = useRef<HTMLInputElement>(null);
  const [over, setOver] = useState(false);
  const [rejected, setRejected] = useState('');

  const receive = useCallback(
    (files: File[]) => {
      const { accepted, messages } = sortFiles(files, accept, maxSize);
      setRejected(messages.join('; '));
      const delivered = multiple ? accepted : accepted.slice(0, 1);
      if (delivered.length > 0) onFiles(delivered);
    },
    [accept, maxSize, multiple, onFiles],
  );

  useEffect(() => {
    if (!paste) return undefined;
    const onPaste = (event: ClipboardEvent) => {
      const files = Array.from(event.clipboardData?.files ?? []);
      if (files.length > 0) receive(files);
    };
    document.addEventListener('paste', onPaste);
    return () => document.removeEventListener('paste', onPaste);
  }, [paste, receive]);

  const shownError = error ?? (rejected || undefined);
  const describedBy = [help ? helpId : null, shownError ? errorId : null].filter(Boolean).join(' ');

  return (
    <div
      {...rest}
      className={[styles.root, className].filter(Boolean).join(' ')}
      onDragEnter={(event) => {
        event.preventDefault();
        setOver(true);
      }}
      onDragOver={(event) => {
        event.preventDefault();
        setOver(true);
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(false);
      }}
      onDrop={(event) => {
        event.preventDefault();
        setOver(false);
        receive(Array.from(event.dataTransfer.files));
      }}
    >
      <button
        type="button"
        className={[styles.drop, over ? styles.over : null].filter(Boolean).join(' ')}
        aria-describedby={describedBy || undefined}
        onClick={() => inputRef.current?.click()}
      >
        <svg
          width="20"
          height="20"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
          aria-hidden="true"
          focusable="false"
        >
          <path d="M12 16V6M7 11l5-5 5 5M5 19h14" />
        </svg>
        <span className={styles.title}>{label}</span>
      </button>
      <input
        ref={inputRef}
        type="file"
        hidden
        accept={accept}
        multiple={multiple}
        onChange={(event) => {
          const files = Array.from(event.currentTarget.files ?? []);
          event.currentTarget.value = '';
          receive(files);
        }}
      />
      {help ? (
        <p id={helpId} className={styles.help}>
          {help}
        </p>
      ) : null}
      {shownError ? (
        <p id={errorId} role="alert" className={styles.error}>
          {shownError}
        </p>
      ) : null}
    </div>
  );
}
