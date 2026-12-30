import { ErrorState } from '../../../ui';
import type { CaseAnswersState } from './use-case-answers';
import styles from './manual-case.module.css';

const TEXTS: Record<CaseAnswersState['saving'], string> = { '': '', salvando: 'Salvando…', salvo: 'Marcas e notas salvas.' };

/** Situação da gravação das marcas e notas, sempre à vista no rodapé. */
export function SaveStatus({ saving, failure, flush }: CaseAnswersState) {
  return (
    <div className={styles.saving}>
      <p role="status" className={styles.status}>
        {TEXTS[saving]}
      </p>
      {failure ? <ErrorState title="Não foi possível salvar as marcas" description={failure} onRetry={() => void flush()} /> : null}
    </div>
  );
}
