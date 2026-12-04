import { useId, useState } from 'react';
import type { PathSpec } from '../../../shared/api';
import { Button } from '../../../ui/button/button';
import { FolderPicker } from '../folder-picker';
import styles from './fields.module.css';
import { toKeyPath } from './path-value';

/** Caminho com digitação e o botão que abre o navegador de pastas. */
export function PathInput({ label, value, spec, error, onChange }: {
  label: string;
  value: string;
  spec: PathSpec;
  error?: string;
  onChange: (valor: string) => void;
}) {
  const base = useId();
  const errorId = `${base}-error`;
  const [open, setOpen] = useState(false);
  return (
    <div className={styles.field}>
      <label htmlFor={`${base}-input`} className={styles.label}>{label}</label>
      <div className={styles.row}>
        <input
          id={`${base}-input`}
          type="text"
          className={[styles.control, styles.mono].join(' ')}
          value={value}
          spellCheck={false}
          aria-invalid={error ? true : undefined}
          aria-describedby={error ? errorId : undefined}
          onInput={(event) => onChange(event.currentTarget.value)}
        />
        <Button aria-label={`Procurar ${label}`} onClick={() => setOpen(true)}>
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z" />
          </svg>
          Procurar
        </Button>
      </div>
      {error ? <p id={errorId} role="alert" className={styles.error}>{error}</p> : null}
      <FolderPicker
        open={open}
        target={spec.alvo}
        title={spec.alvo === 'arquivo' ? 'Escolher arquivo' : 'Escolher pasta'}
        onClose={() => setOpen(false)}
        onChoose={(caminho, harness) => {
          onChange(toKeyPath(caminho, spec.base, harness));
          setOpen(false);
        }}
      />
    </div>
  );
}
