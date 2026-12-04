import { useEffect, useId, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { fetchFolder, type FolderListing, type PathSpec } from '../../shared/api';
import { Button } from '../../ui/button/button';
import styles from './folder-picker.module.css';

const join = (base: string, name: string) => (base === '' ? name : `${base}/${name}`);

/** Diálogo para escolher uma pasta ou um arquivo do projeto, aberto na pasta do harness. */
function FolderIcon() {
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z" />
    </svg>
  );
}

function FileIcon() {
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8l-5-5Z" />
      <path d="M14 3v5h5" />
    </svg>
  );
}

export function FolderPicker({ open, target, title, onChoose, onClose }: {
  open: boolean;
  target: PathSpec['alvo'];
  title: string;
  onChoose: (caminho: string, harness: string) => void;
  onClose: () => void;
}) {
  const titleId = useId();
  const dialogRef = useRef<HTMLDialogElement>(null);
  const request = useRef(0);
  const [listing, setListing] = useState<FolderListing | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');

  function load(path: string) {
    const id = (request.current += 1);
    setLoading(true);
    void fetchFolder(path).then((result) => {
      if (id !== request.current) return;
      setLoading(false);
      if (result.ok) {
        setListing(result.data);
        setError('');
      } else {
        setError(result.message);
      }
    });
  }

  useEffect(() => {
    if (!open) return;
    setListing(null);
    setError('');
    load('');
    const dialog = dialogRef.current;
    dialog?.showModal();
    return () => {
      request.current += 1;
      dialog?.close();
    };
  }, [open]);

  if (!open) return null;

  const go = (path: string) => load(path === '' ? '.' : path);
  const current = listing?.caminho ?? '';

  function onKeyDown(event: KeyboardEvent<HTMLDialogElement>) {
    if (event.key === 'Escape') {
      event.preventDefault();
      onClose();
    }
  }

  return (
    <dialog ref={dialogRef} className={styles.dialog} aria-labelledby={titleId} onKeyDown={onKeyDown} onCancel={(event) => { event.preventDefault(); onClose(); }}>
      <header className={styles.head}>
        <h2 id={titleId} className={styles.title}>{title}</h2>
        {listing ? <p className={styles.path}>Em <code>{current === '' ? 'raiz do projeto' : current}</code></p> : null}
      </header>
      <div className={styles.body}>
        {listing ? (
          <Button size="small" aria-label="Pasta acima" disabled={listing.pai === null} onClick={() => go(listing.pai ?? '')}>
            ↑ Pasta acima
          </Button>
        ) : null}
        {loading ? <p role="status" className={styles.status}>Carregando a pasta…</p> : null}
        {error ? <p role="alert" className={styles.error}>{error}</p> : null}
        {listing ? (
          <ul className={styles.list}>
            {listing.pastas.map((name) => (
              <li key={`p-${name}`}>
                <Button variant="ghost" className={styles.entry} aria-label={`Abrir a pasta ${name}`} onClick={() => go(join(current, name))}>
                  <FolderIcon /> {name}
                </Button>
              </li>
            ))}
            {target === 'arquivo'
              ? listing.arquivos.map((name) => (
                  <li key={`a-${name}`}>
                    <Button variant="ghost" className={styles.entry} aria-label={`Escolher o arquivo ${name}`} onClick={() => onChoose(join(current, name), listing.harness)}>
                      <FileIcon /> {name}
                    </Button>
                  </li>
                ))
              : null}
          </ul>
        ) : null}
        {listing && !loading && listing.pastas.length === 0 && (target === 'pasta' || listing.arquivos.length === 0) ? (
          <p className={styles.status}>Pasta vazia.</p>
        ) : null}
      </div>
      <footer className={styles.foot}>
        <Button onClick={onClose}>Cancelar</Button>
        {target === 'pasta' ? (
          <Button variant="primary" disabled={!listing} onClick={() => listing && onChoose(current, listing.harness)}>
            Escolher esta pasta
          </Button>
        ) : null}
      </footer>
    </dialog>
  );
}
