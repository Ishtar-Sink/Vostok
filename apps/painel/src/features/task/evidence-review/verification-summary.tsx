import { Badge } from '../../../ui/badge/badge';
import type { Verification } from './snippet-checks';
import blockStyles from './evidence-review.module.css';
import styles from './verification-summary.module.css';

const plural = (count: number, singular: string, many: string) => `${count} ${count === 1 ? singular : many}`;

function foundText(found: number, searched: number) {
  if (searched === 0) return 'nenhum para buscar';
  return found === 0 ? 'nenhum encontrado' : plural(found, 'encontrado', 'encontrados');
}

function Rows({ verification }: { verification: Verification }) {
  const { exitCode, excerptFound, excerptSearched, failureFound, failureSearched, notSearched, diverges } = verification;
  return (
    <>
      <dl className={styles.rows}>
        <dt>Código de saída</dt>
        <dd>{exitCode ?? 'não registrado'}</dd>
        <dt>Trechos</dt>
        <dd>{excerptSearched === 0 ? 'nenhum para buscar' : `${excerptFound} de ${excerptSearched} encontrados`}</dd>
        <dt>Sinais de falha</dt>
        <dd>{foundText(failureFound, failureSearched)}</dd>
        <dt>Não buscados</dt>
        <dd>{notSearched}</dd>
      </dl>
      <Badge tone={diverges ? 'danger' : 'success'} className={styles.verdict}>
        {diverges ? 'divergência' : 'sem divergência'}
      </Badge>
    </>
  );
}

/** Resumo da verificação automática, no topo da explicação da evidência. */
export function VerificationSummary({ visual, note, verification }: { visual: boolean; note: string; verification: Verification }) {
  return (
    <section className={blockStyles.block}>
      <h3>Verificação automática</h3>
      <div className={styles.summary}>
        {visual ? (
          <p className={blockStyles.note}>A verificação automática não se aplica a print e vídeo: a conferência é visual.</p>
        ) : note ? (
          <p className={blockStyles.note}>{note}</p>
        ) : (
          <Rows verification={verification} />
        )}
      </div>
    </section>
  );
}
