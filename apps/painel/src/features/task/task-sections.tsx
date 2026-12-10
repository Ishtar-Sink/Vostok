import { formatDate, listOf, type TaskSummary } from '../../shared/api';
import { onLinkClick } from '../../shared/router';
import { statusLabel, statusTone } from '../../shared/status';
import { Badge } from '../../ui/badge/badge';
import { FactGrid, ItemCardSection } from '../../shared/item-page/item-card';
import styles from './task-page.module.css';

type TaskState = Record<string, string>;
type RefBinder = (element: HTMLElement | null) => void;

function TaskLinks({ spec, ids }: { spec: string; ids: string[] }) {
  if (ids.length === 0) return <>—</>;
  return <>{ids.map((id) => <a key={id} href={`/tarefas/${spec}/${id}`} onClick={onLinkClick} className={styles.dep}>{id}</a>)}</>;
}

export function TaskFacts({ state, spec, specTasks, bind }: { state: TaskState; spec: string; specTasks: TaskSummary[] | null; bind: RefBinder }) {
  const waitingOn = listOf(state.waiting_on ?? '');
  const closesAfter = specTasks ? listOf(state.closes_after ?? '').filter((id) => specTasks.find((item) => item.id === id)?.status !== 'done') : [];
  const covers = listOf(state.covers ?? '');
  return (
    <ItemCardSection title="Dados e arquivos" hint={[state.persona, state.profile].filter(Boolean).join(' · ')} headingId="detalhes">
      <FactGrid
        facts={[
          state.wave ? ['Onda', state.wave] : null,
          waitingOn.length > 0 ? ['Espera', `${waitingOn.join(', ')}${state.waiting_reason ? `: ${state.waiting_reason}` : ''}`] : null,
          closesAfter.length > 0 ? ['Fecha depois de', <TaskLinks spec={spec} ids={closesAfter} />] : null,
          ['Depende de', <TaskLinks spec={spec} ids={listOf(state.depends_on ?? '')} />],
          ['Cobre', covers.length === 0 ? '—' : (
            <span ref={bind} className={styles.refList}>
              {covers.map((id) => <button key={id} type="button" className="ref" data-ref={id} aria-haspopup="dialog">{id}</button>)}
            </span>
          )],
          state.profile ? ['Perfil', state.profile] : null,
          state.persona ? ['Persona', state.persona] : null,
          ['Modelo', state.model || '—'],
          ['Aprovada', formatDate(state.approved_at ?? '')],
          ['Tentativas', state.attempts ?? '0'],
        ]}
      />
    </ItemCardSection>
  );
}

export function TaskDetails({ results }: { state?: TaskState; results: [string, string][] }) {
  return (
    <ItemCardSection title="Validação">
      <ul className={styles.results}>
        {results.map(([label, value]) => (
          <li key={label}>
            <span>{label}</span>
            <Badge tone={statusTone(value)}>{value && value !== 'null' ? statusLabel(value) : 'pendente'}</Badge>
          </li>
        ))}
      </ul>
    </ItemCardSection>
  );
}
