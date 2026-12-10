import { useState } from 'react';
import { cancelSpec } from '../../shared/api';
import { Button } from '../../ui/button/button';
import { ConfirmPopover } from '../../ui/confirm-popover/confirm-popover';
import styles from './spec-page.module.css';

export function CancelSection({ id, onCancelled }: { id: string; onCancelled: () => void }) {
  const [open, setOpen] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | undefined>();

  async function confirm(text: string) {
    setLoading(true);
    const result = await cancelSpec(id, text);
    setLoading(false);
    if (result.ok) {
      setOpen(false);
      setError(undefined);
      onCancelled();
      return;
    }
    setError(
      result.tasks.length > 0
        ? `Não dá para cancelar: ${result.tasks.join(', ')} em execução. Peça ao agente, pelo chat, o rollback das tarefas da ${id} e tente de novo.`
        : result.message,
    );
  }

  function close() {
    setOpen(false);
    setError(undefined);
  }

  return (
    <>
      <p className={styles.note}>Arquiva a spec sem documentos finais, com o motivo registrado. Não dá para desfazer pelo painel.</p>
      <div className={styles.cancelAnchor}>
        <Button variant="secondary" className={styles.cancelButton} onClick={() => setOpen(true)}>Cancelar a spec</Button>
        <ConfirmPopover
          open={open}
          title={`Cancelar a ${id}`}
          description="O motivo fica registrado na spec arquivada."
          fieldLabel="Motivo do cancelamento"
          placeholder="Por que a spec não vai seguir"
          required
          requiredMessage="Escreva o motivo."
          confirmLabel="Confirmar o cancelamento"
          cancelLabel="Voltar"
          tone="danger"
          loading={loading}
          error={error}
          onConfirm={confirm}
          onCancel={close}
        />
      </div>
    </>
  );
}
