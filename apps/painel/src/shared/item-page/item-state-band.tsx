import { navigate } from '../router';
import { Button } from '../../ui/button/button';
import { AlertTriangleIcon, EyeIcon } from '../../ui/icons/interface-icons';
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
  /** Botão vermelho que leva à tarefa que trava a spec; `wait` fica junto dele, com a mesma largura. */
  open?: { label: string; href: string };
}

/** Só a conferência tem endereço próprio ou a seção das evidências; as pendências do projeto ficam sem o olho. */
const isReview = (wait: WaitAction) => wait.href !== undefined || wait.section === 'evidencias';

/** Para baixo: 100% só aparece quando tudo terminou. */
const percentOf = ({ done, total }: ItemProgress) => Math.floor((done * 100) / total);

/** Faixa "O essencial": estado, próximo passo e a pendência, sempre à vista. */
export function ItemStateBand({ state, onReveal }: { state: ItemState; onReveal: (section: string) => void }) {
  const { progress, wait, open } = state;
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
            <span className={styles.cellNote}>
              {progress.total > 0 ? <><b className={styles.percent}>{`${percentOf(progress)}%`}</b> · </> : null}
              {state.status}
            </span>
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
        {open || wait ? (
          <div className={open && wait ? styles.pair : styles.actions}>
            {open ? <Button variant="danger" className={styles.openBlocked} icon={<AlertTriangleIcon size={16} />} onClick={() => navigate(open.href)}>{open.label}</Button> : null}
            {wait ? (
              <Button variant="primary" icon={isReview(wait) ? <EyeIcon size={16} /> : undefined} onClick={() => (wait.href ? navigate(wait.href) : onReveal(wait.section ?? ''))}>{wait.label}</Button>
            ) : null}
          </div>
        ) : null}
        {!state.pendency && !wait && !open ? <span className={styles.cellMuted}>Sem pendência</span> : null}
      </div>
    </section>
  );
}
