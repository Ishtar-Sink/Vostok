import type { Subtask, SubtaskList } from '../../../shared/api';
import { ItemCardSection } from '../../../shared/item-page/item-card';
import card from '../../../shared/item-page/item-page.module.css';
import { onLinkClick } from '../../../shared/router';
import { subtaskHref } from '../../../shared/work-address';
import { StatusBadge } from '../../../shared/work-item/status-badge';
import { Badge } from '../../../ui/badge/badge';
import { NO_DELIVERY, NO_DESCRIPTION, ResultLine } from './subtask-result';
import styles from './subtask-section.module.css';

/** A concluída diz o que entregou; as outras, o que são. */
function summaryOf({ status, delivery, description }: Subtask): string {
  if (status === 'done') return delivery ? `Entrega: ${delivery}` : NO_DELIVERY;
  return description.replace(/`/g, '') || NO_DESCRIPTION;
}

function SubtaskItem({ subtask, href, isNext }: { subtask: Subtask; href: string; isNext: boolean }) {
  return (
    <li aria-current={isNext ? 'step' : undefined}>
      <span className={styles.titleLine}>
        <span className={card.logMeta}>{subtask.id}</span>
        <a href={href} onClick={onLinkClick} className={styles.link}>{subtask.title}</a>
        <StatusBadge status={subtask.status} />
        {isNext ? <Badge tone="primary">próxima</Badge> : null}
      </span>
      <span className={styles.summary}>{summaryOf(subtask)}</span>
      <ResultLine subtask={subtask} />
      {subtask.reason ? <span className={card.logFaint}>{`Sem teste: ${subtask.reason}`}</span> : null}
    </li>
  );
}

/** Seção "Subtarefas" da página da tarefa: só mostra o andamento, sem controles. */
export function SubtaskSection({ subtasks, spec, task }: { subtasks: SubtaskList; spec: string; task: string }) {
  return (
    <ItemCardSection title="Subtarefas" hint={`${String(subtasks.done)} de ${String(subtasks.total)}`} headingId="subtarefas">
      <ol className={card.logList}>
        {subtasks.items.map((subtask) => (
          <SubtaskItem key={subtask.id} subtask={subtask} href={subtaskHref(spec, task, subtask.id)} isNext={subtask.id === subtasks.current && subtask.status !== 'cancelled'} />
        ))}
      </ol>
    </ItemCardSection>
  );
}
