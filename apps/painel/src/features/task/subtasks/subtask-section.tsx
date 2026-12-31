import type { Subtask, SubtaskList } from '../../../shared/api';
import { ItemCardSection } from '../../../shared/item-page/item-card';
import card from '../../../shared/item-page/item-page.module.css';
import { StatusBadge } from '../../../shared/work-item/status-badge';
import { Badge } from '../../../ui/badge/badge';
import styles from './subtask-section.module.css';

/** Os textos do terminal; `status` é o do selo que dá o ícone e a cor. */
const STATES: Record<Subtask['status'], { status: string; label: string }> = {
  pending: { status: 'pending', label: 'a fazer' },
  red: { status: 'in_progress', label: 'código a escrever' },
  done: { status: 'done', label: 'feita' },
};

const resultText = (exit: number) => (exit === 0 ? 'passou (0)' : `falhou (${String(exit)})`);

function warningOf(subtask: Subtask): string | null {
  if (subtask.test_changed) return 'o teste mudou depois da falha';
  return subtask.before_exit === 0 ? 'já passava antes' : null;
}

function ResultLine({ subtask }: { subtask: Subtask }) {
  const { before_exit: before, after_exit: after } = subtask;
  const warning = warningOf(subtask);
  if (before === null && after === null && warning === null) return null;
  return (
    <span className={card.logLine}>
      {before === null ? null : <span>{`Antes: ${resultText(before)}`}</span>}
      {after === null ? null : <span>{`Depois: ${resultText(after)}`}</span>}
      {warning === null ? null : <Badge tone="warning">{warning}</Badge>}
    </span>
  );
}

function SubtaskItem({ subtask, isNext }: { subtask: Subtask; isNext: boolean }) {
  const state = STATES[subtask.status];
  return (
    <li aria-current={isNext ? 'step' : undefined}>
      <span className={styles.titleLine}>
        <span className={card.logMeta}>{subtask.id}</span>
        <span>{subtask.title}</span>
        <StatusBadge status={state.status} label={state.label} />
        {isNext ? <Badge tone="primary">próxima</Badge> : null}
      </span>
      <ResultLine subtask={subtask} />
      {subtask.reason ? <span className={card.logFaint}>{`Sem teste: ${subtask.reason}`}</span> : null}
    </li>
  );
}

/** Seção "Subtarefas" da página da tarefa: só mostra o andamento, sem controles. */
export function SubtaskSection({ subtasks }: { subtasks: SubtaskList }) {
  return (
    <ItemCardSection title="Subtarefas" hint={`${String(subtasks.done)} de ${String(subtasks.total)}`} headingId="subtarefas">
      <ol className={card.logList}>
        {subtasks.items.map((subtask) => (
          <SubtaskItem key={subtask.id} subtask={subtask} isNext={subtask.id === subtasks.current} />
        ))}
      </ol>
    </ItemCardSection>
  );
}
