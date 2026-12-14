import { navigate } from '../router';
import { Button } from '../../ui/button/button';
import { CopyButton } from '../../ui/copy-button/copy-button';
import { ProgressRing } from '../work-item/progress-ring';
import styles from './item-page.module.css';

export interface ItemProgress { done: number; total: number; unit: string }
export interface WaitAction { label: string; section?: string; href?: string }
export interface ItemState {
  progress: ItemProgress | null;
  status: string;
  nextLabel: 'Próximo passo' | 'Parado' | 'Fim';
  next: string;
  aval: string;
  avalOn: boolean;
  blocked: boolean;
  /** Texto da célula Pendência, com as palavras de todo lugar; vazio quando nada espera ninguém. */
  pendency: string;
  /** Frases sob a pendência, como "Evidências conferidas. A finalização começa com “conferi” no chat." */
  pendencyNotes?: string[];
  /** Frase que o botão de copiar copia, ao lado das frases; sem ele, não há botão. */
  copy?: string;
  wait: WaitAction | null;
}

/** Faixa "O essencial": estado, próximo passo e a pendência, sempre à vista. */
export function ItemStateBand({ state, onReveal }: { state: ItemState; onReveal: (section: string) => void }) {
  const { progress, wait } = state;
  return (
    <section aria-label="O essencial" className={styles.band}>
      <div className={styles.cell}>
        <span className={styles.cellLabel}>Estado</span>
        {progress ? (
          <>
            <span className={styles.cellValue}>
              <ProgressRing done={progress.done} total={progress.total} size={22} blocked={state.blocked} />
              <b>{`${progress.done} de ${progress.total}`}</b> {progress.unit}
            </span>
            <span className={styles.cellNote}>{state.status}</span>
          </>
        ) : (
          <span className={styles.cellValue}>{state.status}</span>
        )}
      </div>
      <div className={styles.cell}>
        <span className={styles.cellLabel}>{state.nextLabel}</span>
        <span className={styles.cellValue}>{state.next}</span>
        <span className={styles.cellNote}>
          {state.avalOn ? <span className={styles.avalMark} aria-hidden="true" /> : null}
          {state.aval}
        </span>
      </div>
      <div className={`${styles.cell} ${styles.wait}`}>
        <span className={styles.cellLabel}>Pendência</span>
        {state.pendency ? <span className={styles.cellValue}>{state.pendency}</span> : null}
        {(state.pendencyNotes ?? []).map((note) => <span className={styles.cellNote} key={note}>{note}</span>)}
        {state.copy ? <CopyButton text={state.copy} label={`Copiar a frase “${state.copy}”`} /> : null}
        {wait ? (
          <Button variant="primary" onClick={() => (wait.href ? navigate(wait.href) : onReveal(wait.section ?? ''))}>{wait.label}</Button>
        ) : null}
        {!state.pendency && !wait ? <span className={styles.cellMuted}>Nenhuma</span> : null}
      </div>
    </section>
  );
}
