import { formatDate, type SpecMeta, type TaskSummary } from '../../shared/api';
import { ChildRows } from '../../shared/item-page/child-rows';
import { onLinkClick } from '../../shared/router';
import { statusLabel } from '../../shared/status';
import page from '../../shared/page.module.css';
import { FactGrid, ItemCardSection } from '../../shared/item-page/item-card';
import card from '../../shared/item-page/item-page.module.css';
import styles from './spec-page.module.css';

export const TYPE_LABELS: Record<string, string> = { feature: 'Recurso', improvement: 'Melhoria', fix: 'Correção', study: 'Estudo', analysis: 'Análise' };

export function SpecChildren({ meta, tasks }: { meta: SpecMeta; tasks: TaskSummary[] }) {
  return (
    <>
      <div className={styles.childrenHead}>
        <a href={`/tarefas?spec=${meta.id}`} onClick={onLinkClick} className={page.link}>Ver no quadro</a>
      </div>
      <ChildRows
        label="Tarefas da spec"
        rows={tasks.map((task) => ({ level: 'task', id: task.id, title: task.title, href: `/tarefas/${meta.id}/${task.id}`, detail: task.wave ? `onda ${task.wave}` : 'sem onda', status: task.status }))}
      />
    </>
  );
}

export function SpecReviews({ meta, tasks }: { meta: SpecMeta; tasks: TaskSummary[] }) {
  const reviewing = tasks.filter((task) => (task.pending_reviews ?? 0) > 0);
  return (
    <ChildRows
      label="Evidências a conferir"
      rows={reviewing.map((task) => ({ level: 'task', id: task.id, title: task.title, href: `/tarefas/${meta.id}/${task.id}#evidencias`, detail: `${task.pending_reviews} a conferir`, status: task.status }))}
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
          ['Criada', formatDate(meta.created_at)],
          ['Aprovada', formatDate(meta.approved_at)],
          cancelled && ['Cancelada', formatDate(meta.cancelled_at ?? '')],
          cancelled && ['Motivo', meta.cancel_reason || '—'],
          ['Ajustes', meta.adjustments || '0'],
        ]}
      />
      <p className={card.path}>{path}</p>
    </ItemCardSection>
  );
}
