import type { Verification } from './snippet-checks';
import styles from './verification-summary.module.css';

type Tone = 'good' | 'bad' | 'neutral';

interface Row {
  label: string;
  value: string;
  tone: Tone;
}

const NOTHING = { value: 'nenhum para buscar', tone: 'neutral' } as const;

function failureRow(found: number, searched: number) {
  if (searched === 0) return NOTHING;
  if (found === 0) return { value: 'nenhum encontrado', tone: 'good' } as const;
  return { value: `${String(found)} ${found === 1 ? 'encontrado' : 'encontrados'}`, tone: 'bad' } as const;
}

function rowsOf({ exitCode, excerptFound, excerptSearched, failureFound, failureSearched, notSearched }: Verification): Row[] {
  const exit = exitCode === null ? ({ value: 'não registrado', tone: 'neutral' } as const) : ({ value: exitCode, tone: exitCode === '0' ? 'good' : 'bad' } as const);
  const excerpt =
    excerptSearched === 0
      ? NOTHING
      : ({ value: `${String(excerptFound)} de ${String(excerptSearched)} encontrados`, tone: excerptFound === excerptSearched ? 'good' : 'bad' } as const);
  const rows: Row[] = [
    { label: 'Código de saída', ...exit },
    { label: 'Trecho esperado', ...excerpt },
    { label: 'Sinais de falha', ...failureRow(failureFound, failureSearched) },
  ];
  if (notSearched > 0) rows.push({ label: 'Textos não buscados', value: String(notSearched), tone: 'neutral' });
  return rows;
}

function verdictOf(visual: boolean, note: string, diverges: boolean): { text: string; tone: Tone } | null {
  if (visual) return { text: 'não se aplica', tone: 'neutral' };
  if (note) return null;
  return diverges ? { text: 'divergência', tone: 'bad' } : { text: 'sem divergência', tone: 'good' };
}

interface VerificationSummaryProps {
  visual: boolean;
  video: boolean;
  /** Mensagem no lugar das linhas enquanto o log não está disponível. */
  note: string;
  verification: Verification;
}

/** Resumo da verificação automática em tabela, no topo da explicação da evidência. */
export function VerificationSummary({ visual, video, note, verification }: VerificationSummaryProps) {
  const verdict = verdictOf(visual, note, verification.diverges);
  const message = visual ? `Conferência visual: compare a ${video ? 'gravação' : 'imagem'} com “Onde olhar”.` : note;
  return (
    <section className={styles.table}>
      <div className={styles.head}>
        <h3>Verificação automática</h3>
        {verdict ? <span className={styles[verdict.tone]}>{verdict.text}</span> : null}
      </div>
      {message ? (
        <p className={styles.row}>{message}</p>
      ) : (
        <dl className={styles.rows}>
          {rowsOf(verification).map(({ label, value, tone }) => (
            <div key={label} className={styles.row}>
              <dt>{label}</dt>
              <dd className={styles[tone]}>{value}</dd>
            </div>
          ))}
        </dl>
      )}
    </section>
  );
}
