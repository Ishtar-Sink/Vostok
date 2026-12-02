import { formatDate, type AutonomyDecision, type SpecAutonomy } from '../../shared/api';
import { statusLabel } from '../../shared/status';
import { Badge } from '../../ui/badge/badge';
import page from '../../shared/page.module.css';
import styles from './spec-page.module.css';

export const SPEC_STATUS_ORDER = ['draft', 'refined', 'approved', 'planned', 'implemented', 'archived'];

export function autonomyState(status: string, autonomy: SpecAutonomy): 'ativa' | 'encerrada' | 'revogada' {
  if (autonomy.revogado) return 'revogada';
  const reached = SPEC_STATUS_ORDER.indexOf(status);
  const goal = SPEC_STATUS_ORDER.indexOf(autonomy.ate);
  return reached >= 0 && goal >= 0 && reached >= goal ? 'encerrada' : 'ativa';
}

const STATE_BADGE = {
  ativa: { tone: 'info', label: 'Ativa' },
  encerrada: { tone: 'neutral', label: 'Encerrada' },
  revogada: { tone: 'neutral', label: 'Revogada' },
} as const;

/** Estado da condução autônoma e decisões registradas, só para leitura (SPEC-082). */
export function AutonomyPanel({ status, autonomy, decisions }: { status: string; autonomy: SpecAutonomy | null; decisions: AutonomyDecision[] }) {
  if (!autonomy && decisions.length === 0) return null;
  const badge = autonomy ? STATE_BADGE[autonomyState(status, autonomy)] : null;
  return (
    <section aria-labelledby="conducao-autonoma">
      <p id="conducao-autonoma" className={page.asideTitle}>Condução autônoma</p>
      {autonomy && badge ? (
        <>
          <Badge tone={badge.tone}>{badge.label}</Badge>
          <dl className={page.meta}>
            <div><dt>Desde</dt><dd>{statusLabel(autonomy.desde)}</dd></div>
            <div><dt>Até</dt><dd>{statusLabel(autonomy.ate)}</dd></div>
            <div><dt>Motivo</dt><dd>{autonomy.motivo}</dd></div>
            <div><dt>Aval dado em</dt><dd>{formatDate(autonomy.data)}</dd></div>
          </dl>
        </>
      ) : null}
      {decisions.length > 0 ? (
        <ol aria-label="Decisões registradas" className={styles.decisions}>
          {decisions.map((item) => (
            <li key={`${item.number}-${item.date}`}>
              <span className={styles.decisionMeta}>{`#${item.number} · ${item.stage} · ${formatDate(item.date)}`}</span>
              <span>{item.decision}</span>
              <span className={styles.checks}>{item.checks}</span>
              <span className={styles.source}>Fonte: {item.source || 'não informada'}</span>
            </li>
          ))}
        </ol>
      ) : (
        <p className={styles.note}>Nenhuma decisão registrada.</p>
      )}
    </section>
  );
}
