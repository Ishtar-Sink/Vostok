import type { Subtask } from '../../../shared/api';
import card from '../../../shared/item-page/item-page.module.css';
import { Badge } from '../../../ui/badge/badge';

export const NO_DELIVERY = 'Sem entrega registrada.';
export const NO_DESCRIPTION = 'Sem descrição.';

const resultText = (exit: number) => (exit === 0 ? 'passou (0)' : `falhou (${String(exit)})`);

function warningOf(subtask: Subtask): string | null {
  if (subtask.test_changed) return 'o teste mudou depois da falha';
  return subtask.before_exit === 0 ? 'já passava antes' : null;
}

function missingOf({ stage, kind }: Subtask): string | null {
  if (stage === null) return null;
  if (stage === 'codigo') return 'Falta o código';
  return kind === 'prova' ? 'Falta rodar a prova' : 'Falta o teste';
}

/** O que falta na subtarefa da vez e os resultados que já existem; `empty` é o texto para quando não há nada. */
export function ResultLine({ subtask, empty }: { subtask: Subtask; empty?: string }) {
  const { before_exit: before, after_exit: after } = subtask;
  const missing = missingOf(subtask);
  const warning = warningOf(subtask);
  if (missing === null && before === null && after === null && warning === null) {
    return empty ? <span className={card.muted}>{empty}</span> : null;
  }
  return (
    <span className={card.logLine}>
      {missing === null ? null : <span>{missing}</span>}
      {before === null ? null : <span>{`Antes: ${resultText(before)}`}</span>}
      {after === null ? null : <span>{`Depois: ${resultText(after)}`}</span>}
      {warning === null ? null : <Badge tone="warning">{warning}</Badge>}
    </span>
  );
}
