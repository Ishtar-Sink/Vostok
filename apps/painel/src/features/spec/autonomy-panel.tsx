import { formatDate, type AutonomyDecision, type SpecAutonomy } from '../../shared/api';
import { statusLabel } from '../../shared/status';
import { FactGrid, ItemCardSection } from '../../shared/item-page/item-card';
import { Badge } from '../../ui/badge/badge';
import card from '../../shared/item-page/item-page.module.css';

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

/** Estado da condução autônoma e decisões registradas, só para leitura (SPEC-082), em seções do cartão da aba. */
export function AutonomyPanel({ status, autonomy, decisions }: { status: string; autonomy: SpecAutonomy | null; decisions: AutonomyDecision[] }) {
  if (!autonomy && decisions.length === 0) return null;
  const state = autonomy ? autonomyState(status, autonomy) : null;
  const badge = state ? STATE_BADGE[state] : null;
  return (
    <>
      {autonomy && badge ? (
        <ItemCardSection title="Condução autônoma" hint={`${state} · até ${statusLabel(autonomy.ate)}`} headingId="conducao-autonoma">
          <span><Badge tone={badge.tone}>{badge.label}</Badge></span>
          <FactGrid
            facts={[
              ['Desde', statusLabel(autonomy.desde)],
              ['Até', statusLabel(autonomy.ate)],
              ['Motivo', autonomy.motivo],
              ['Aval dado em', formatDate(autonomy.data)],
            ]}
          />
        </ItemCardSection>
      ) : null}
      <ItemCardSection title="Decisões registradas" hint={String(decisions.length)}>
        {decisions.length > 0 ? (
          <ol aria-label="Decisões registradas" className={card.logList}>
            {decisions.map((item) => (
              <li key={`${item.number}-${item.date}`}>
                <span className={card.logMeta}>{`#${item.number} · ${item.stage} · ${formatDate(item.date)}`}</span>
                <span>{item.decision}</span>
                {item.checks && item.checks !== '-' ? <span className={card.logMono}>{item.checks}</span> : null}
                <span className={card.logFaint}>Fonte: {item.source || 'não informada'}</span>
              </li>
            ))}
          </ol>
        ) : (
          <p className={card.muted}>Nenhuma decisão registrada.</p>
        )}
      </ItemCardSection>
    </>
  );
}
