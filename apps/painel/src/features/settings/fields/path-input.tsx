import { useState } from 'react';
import type { PathSpec } from '../../../shared/api';
import { Button } from '../../../ui/button/button';
import { TextField } from '../../../ui/text-field/text-field';
import { FolderPicker } from '../folder-picker';
import styles from './fields.module.css';
import { toKeyPath } from './path-value';

/** Caminho com digitação e o botão que abre o navegador de pastas. */
export function PathInput({ label, hideLabel, value, spec, error, onChange }: {
  label: string;
  hideLabel?: boolean;
  value: string;
  spec: PathSpec;
  error?: string;
  onChange: (valor: string) => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <div className={styles.field}>
      <div className={styles.row}>
        <TextField label={label} hideLabel={hideLabel} value={value} error={error} spellCheck={false} className={styles.mono} onChange={(event) => onChange(event.currentTarget.value)} />
        <Button aria-label={`Procurar ${label}`} onClick={() => setOpen(true)}>
          <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z" />
          </svg>
          Procurar
        </Button>
      </div>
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
