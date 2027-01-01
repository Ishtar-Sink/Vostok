import { formatDate, type SpecMeta, type TaskSummary } from '../../shared/api';
import { ChildRows } from '../../shared/item-page/child-rows';
import { onLinkClick } from '../../shared/router';
import { KanbanIcon } from '../../ui/icons';
import { statusLabel } from '../../shared/status';
import type { StorySummary } from '../../shared/story-api';
import page from '../../shared/page.module.css';
import { FactGrid, ItemCardSection } from '../../shared/item-page/item-card';
import card from '../../shared/item-page/item-page.module.css';
import styles from './spec-page.module.css';
import { SpecTasks } from './spec-tasks';

export const TYPE_LABELS: Record<string, string> = { feature: 'Recurso', improvement: 'Melhoria', fix: 'Correção', study: 'Estudo', analysis: 'Análise' };

export function SpecChildren({ meta, tasks, archived, stories }: { meta: SpecMeta; tasks: TaskSummary[]; archived?: boolean; stories?: StorySummary[] }) {
  return (
    <>
      <SpecTasks spec={meta.id} tasks={tasks} archived={archived} stories={stories} />
      {tasks.length > 0 && (
        <div className={styles.childrenFoot}>
          <a href={`/tarefas?spec=${meta.id}`} onClick={onLinkClick} className={page.link}><KanbanIcon />Ver no quadro</a>
        </div>
      )}
    </>
  );
}

const noun = (count: number, one: string, many: string) => `${String(count)} ${count === 1 ? one : many}`;

export function evidenceSummary(task: TaskSummary): string {
  const counts = task.evidence_counts ?? { a_conferir: task.pending_reviews ?? 0, nao_geradas: 0, recusadas: 0, conferidas: 0 };
  const blocked = counts.bloqueadas ? [noun(counts.bloqueadas, 'bloqueada', 'bloqueadas')] : [];
  return [`${String(counts.a_conferir)} a conferir`, ...blocked, noun(counts.nao_geradas, 'não gerada', 'não geradas'), noun(counts.recusadas, 'recusada', 'recusadas'), noun(counts.conferidas, 'conferida', 'conferidas')].join(' · ');
}

export function SpecReviews({ meta, tasks }: { meta: SpecMeta; tasks: TaskSummary[] }) {
  return (
    <ChildRows
      label="Evidências por tarefa"
      rows={tasks.map((task) => ({ level: 'task', id: task.id, title: task.title, href: `/tarefas/${meta.id}/${task.id}?aba=evidencias`, detail: evidenceSummary(task), status: task.status }))}
    />
  );
}

export function SpecDetails({ meta, path }: { meta: SpecMeta; path: string }) {
  const cancelled = meta.status === 'cancelled';
  return (
    <ItemCardSection title="Dados e arquivos" hint={[TYPE_LABELS[meta.type] ?? meta.type, meta.author].filter(Boolean).join(' · ')} headingId="detalhes">
      <FactGrid
        facts={[
          ['Status', statusLabel(meta.status)],
          ['Tipo', TYPE_LABELS[meta.type] ?? meta.type],
          ['Autor', meta.author],
          ['Projeto', meta.parent || '—'],
          ['Onda', meta.project_wave || '—'],
          ['Criada', formatDate(meta.created_at)],
          ['Refinada', formatDate(meta.refined_at)],
          ['Aprovada', formatDate(meta.approved_at)],
          ['Atualizada', formatDate(meta.updated_at)],
          cancelled && ['Cancelada', formatDate(meta.cancelled_at ?? '')],
          cancelled && ['Motivo', meta.cancel_reason || '—'],
          ['Ajustes', meta.adjustments || '0'],
        ]}
      />
      <p className={card.path}>{path}</p>
    </ItemCardSection>
  );
}
