import { useId, useRef, useState } from 'react';
import { ConfirmDialog, FileDrop, SegmentedField } from '../../../ui';
import type { ManualAttachment as Attachment, ManualProgress, Stage } from './manual-api';
import { ManualAttachment } from './manual-attachment';
import styles from './manual-case.module.css';
import type { ManualCaseState } from './use-manual-case';

const STAGES: { value: Stage; label: string; column: string }[] = [
  { value: 'antes', label: 'Antes', column: 'Antes da mudança' },
  { value: 'depois', label: 'Depois', column: 'Depois da mudança' },
];

interface ColumnProps {
  title: string;
  items: Attachment[];
  sha256: string;
  busy: boolean;
  onRemove?: (item: Attachment) => void;
}

function Column({ title, items, sha256, busy, onRemove }: ColumnProps) {
  const id = useId();
  return (
    <section aria-labelledby={id} className={styles.part}>
      <h3 id={id}>{title}</h3>
      {items.length === 0 ? (
        <p className={styles.note}>Nenhum anexo. Anexar é opcional.</p>
      ) : (
        <ul className={styles.list}>
          {items.map((item) => (
            <ManualAttachment key={`${item.etapa}/${item.arquivo}`} item={item} sha256={sha256} busy={busy} onRemove={onRemove && (() => onRemove(item))} />
          ))}
        </ul>
      )}
    </section>
  );
}

function RemoveDialog({ item, onConfirm, onCancel }: { item: Attachment | null; onConfirm: () => void; onCancel: () => void }) {
  return (
    <ConfirmDialog
      open={item !== null}
      title="Remover o anexo"
      description={`${item?.arquivo ?? ''} será apagado da pasta do teste.`}
      confirmLabel="Remover"
      onConfirm={onConfirm}
      onCancel={onCancel}
      // as setas trocariam de evidência com a janela aberta
      onKeyDown={(event) => event.stopPropagation()}
    />
  );
}

export interface ManualAttachmentsProps {
  progress: ManualProgress;
  state: ManualCaseState;
  /** O roteiro pede o teste de antes. */
  hasBefore: boolean;
  /** Etapa escolhida ao abrir o caso. */
  firstStage: Stage;
  editable: boolean;
}

/** Anexos do teste manual, com o envio e a remoção. */
export function ManualAttachments({ progress, state, hasBefore, firstStage, editable }: ManualAttachmentsProps) {
  const { anexos, sha256 } = progress;
  const { busy, status, error, send, remove } = state;
  const [stage, setStage] = useState(firstStage);
  const [removing, setRemoving] = useState<Attachment | null>(null);
  const statusRef = useRef<HTMLParagraphElement>(null);
  const split = hasBefore || anexos.some((item) => item.etapa === 'antes');
  const shared = { sha256, busy, onRemove: editable ? setRemoving : undefined };
  const label = STAGES.find((item) => item.value === stage)?.label;

  async function confirm() {
    if (!removing) return;
    setRemoving(null);
    await remove(removing);
    // o botão que tinha o foco sumiu ou foi desligado durante a gravação
    statusRef.current?.focus();
  }

  return (
    <>
      {split ? (
        <div className={styles.columns}>
          {STAGES.map(({ value, column }) => (
            <Column key={value} title={column} items={anexos.filter((item) => item.etapa === value)} {...shared} />
          ))}
        </div>
      ) : (
        <Column title="Anexos" items={anexos} {...shared} />
      )}
      {editable ? (
        <div className={styles.send}>
          {split ? <SegmentedField label="Etapa do anexo" options={STAGES} value={stage} onChange={(value) => setStage(value as Stage)} /> : null}
          <FileDrop label={split ? `Anexar em ${label}` : 'Anexar arquivo'} multiple paste error={error || undefined} onFiles={(files) => send(files, split ? stage : 'depois')} />
        </div>
      ) : null}
      <p ref={statusRef} role="status" tabIndex={-1} className={styles.status}>
        {status}
      </p>
      <RemoveDialog item={removing} onConfirm={() => void confirm()} onCancel={() => setRemoving(null)} />
    </>
  );
}
