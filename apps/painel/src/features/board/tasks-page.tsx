import { useState } from 'react';
import { useSearchParam } from '../../shared/router';
import { Button } from '../../ui/button/button';
import { useResource, type Overview } from '../../shared/api';
import { SelectField } from '../../ui/select-field/select-field';
import { ErrorState } from '../../ui/error-state/error-state';
import { LoadingState } from '../../ui/loading-state/loading-state';
import { Badge } from '../../ui/badge/badge';
import { WorkFrame } from '../work/work-frame';
import type { WorkState } from '../work/work-rows';
import { EmptyState } from '../../ui/empty-state/empty-state';
import { ViewSwitcher, type ViewOption } from '../../ui/view-switcher/view-switcher';
import { BlocksIcon, ListIcon } from '../../ui/view-switcher/view-icons';
import { Board, type BoardGroup, type BoardOrder, type BoardView } from './board';
import styles from './board.module.css';

const GROUPS: { value: BoardGroup; label: string }[] = [{ value: 'etapa', label: 'Etapa' }, { value: 'spec', label: 'Spec' }, { value: 'onda', label: 'Onda' }];
const VIEWS: ViewOption[] = [{ value: 'lista', label: 'Lista', icon: <ListIcon /> }, { value: 'blocos', label: 'Blocos', icon: <BlocksIcon /> }];
const ORDERS: { value: BoardOrder; label: string }[] = [{ value: 'numero', label: 'Número' }, { value: 'spec', label: 'Spec' }, { value: 'onda', label: 'Onda' }];

function readChoice(key: string, allowed: string[] | null, fallback: string): string {
  try {
    const value = localStorage.getItem(`vostok.quadro.${key}`);
    return value === null || (allowed && !allowed.includes(value)) ? fallback : value;
  } catch {
    return fallback;
  }
}

function saveChoice(key: string, value: string) {
  try {
    localStorage.setItem(`vostok.quadro.${key}`, value);
  } catch {
    // sem armazenamento disponível, a escolha vale só até recarregar
  }
}

/** Opções do filtro, sempre com o valor escolhido para o filtro guardado continuar visível. */
function withSelected(values: string[], selected: string): string[] {
  return selected === 'todas' || values.includes(selected) ? values : [...values, selected];
}

function Choice({ label, value, options, onChange }: { label: string; value: string; options: { value: string; label: string }[]; onChange: (value: string) => void }) {
  return <div className={styles.choice}><SelectField label={label} value={value} options={options} onChange={onChange} /></div>;
}

export function TasksPage({ version }: { version: number }) {
  const overview = useResource<Overview>('/api/visao', version);
  const [specParam, setSpecParam] = useSearchParam('spec');
  const spec = specParam ?? 'todas';
  const setSpec = (value: string) => setSpecParam(value === 'todas' ? null : value);
  const [visualizacao, setVisualizacao] = useState(() => readChoice('visualizacao', VIEWS.map((item) => item.value), 'lista'));
  const [agrupamento, setAgrupamento] = useState(() => readChoice('agrupamento', GROUPS.map((item) => item.value), 'etapa'));
  const [ordem, setOrdem] = useState(() => readChoice('ordem', ORDERS.map((item) => item.value), 'numero'));
  const [onda, setOnda] = useState(() => readChoice('onda', null, 'todas'));
  const [persona, setPersona] = useState(() => readChoice('persona', null, 'todas'));
  const [state, setState] = useState<WorkState>('ativas');
  const choose = (key: string, set: (value: string) => void) => (value: string) => { set(value); saveChoice(key, value); };
  if (overview.kind === 'loading') return <LoadingState label="Carregando as tarefas" rows={6} />;
  if (overview.kind === 'error') return <ErrorState title="Não foi possível ler o harness" description={overview.message} retryLabel="Tentar de novo" onRetry={overview.retry} />;

  const specs = overview.data.specs.filter((item) => item.tasks.length > 0);
  const chosenSpec = specs.find((item) => item.meta.id === spec);
  const everyTask = specs.flatMap((item) => item.tasks);
  const waves = withSelected([...new Set(everyTask.map((task) => task.wave).filter(Boolean))].sort((a, b) => Number(a) - Number(b)), onda);
  const personas = withSelected([...new Set(everyTask.map((task) => task.persona).filter(Boolean))].sort(), persona);
  const tasks = specs
    .filter((item) => spec === 'todas' || item.meta.id === spec)
    .flatMap((item) => item.tasks.map((task) => ({ ...task, spec: item.meta.id })))
    .filter((task) => (onda === 'todas' || task.wave === onda) && (persona === 'todas' || task.persona === persona));

  const total = specs.reduce((sum, item) => sum + item.tasks.length, 0);
  const specOptions = [
    { value: 'todas', label: `Todas (${total})` },
    ...specs.map((item) => ({ value: item.meta.id, label: `${item.meta.id} (${item.tasks.length})` })),
    ...(spec !== 'todas' && !chosenSpec ? [{ value: spec, label: spec }] : []),
  ];
  const specChoice = <Choice label="Spec" value={spec} options={specOptions} onChange={setSpec} />;
  if (spec !== 'todas' && !chosenSpec) {
    return (
      <WorkFrame view="quadro" state={state} onStateChange={setState}>
        {specChoice}
        <EmptyState title="Spec não encontrada" description={`A ${spec} não está entre as specs abertas com tarefas.`} action={<Button variant="secondary" onClick={() => setSpec('todas')}>Ver todas as specs</Button>} />
      </WorkFrame>
    );
  }

  const options = (
    <>
      <div className={`${styles.choice} ${styles.viewControl}`}>
        <span aria-hidden="true">Visualização</span>
        <ViewSwitcher label="Visualização" options={VIEWS} value={visualizacao} onChange={choose('visualizacao', setVisualizacao)} />
      </div>
      {visualizacao === 'lista' ? <Choice label="Agrupar por" value={agrupamento} options={GROUPS} onChange={choose('agrupamento', setAgrupamento)} /> : null}
      <Choice label="Ordenar por" value={ordem} options={ORDERS} onChange={choose('ordem', setOrdem)} />
    </>
  );

  return (
    <WorkFrame view="quadro" state={state} onStateChange={setState}>
      {state === 'arquivadas' ? (
        <EmptyState title="Sem tarefas das specs arquivadas" description="A spec arquivada guarda só a contagem de tarefas; veja-a na Lista." />
      ) : (
        <>
          <div className={styles.controls} role="group" aria-label="Organizar o quadro">
            {specChoice}
            <Choice label="Onda" value={onda} options={[{ value: 'todas', label: 'Todas' }, ...waves.map((wave) => ({ value: wave, label: `Onda ${wave}` }))]} onChange={choose('onda', setOnda)} />
            <Choice label="Persona" value={persona} options={[{ value: 'todas', label: 'Todas' }, ...personas.map((item) => ({ value: item, label: item }))]} onChange={choose('persona', setPersona)} />
            {chosenSpec ? <span className={styles.chosenSpec}><Badge tone="primary">{chosenSpec.meta.id}</Badge>{chosenSpec.meta.title}</span> : null}
          </div>
          {tasks.length === 0 ? (
            <EmptyState title="Nenhuma tarefa com esses filtros" description="Troque a spec, a onda ou a persona para ver outras tarefas." />
          ) : (
            <Board tasks={tasks} showSpec={spec === 'todas'} view={visualizacao as BoardView} group={visualizacao === 'blocos' ? 'etapa' : (agrupamento as BoardGroup)} order={ordem as BoardOrder} options={options} />
          )}
        </>
      )}
    </WorkFrame>
  );
}
