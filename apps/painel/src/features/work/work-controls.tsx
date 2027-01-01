import { navigate, onLinkClick } from '../../shared/router';
import { WORK_LEVELS, workHref, type WorkParams, type WorkState } from '../../shared/work-address';
import { Button } from '../../ui/button/button';
import { LayersIcon, ListIcon } from '../../ui/icons';
import { SegmentedField } from '../../ui/segmented-field/segmented-field';
import { Switch } from '../../ui/switch/switch';
import { TextField } from '../../ui/text-field/text-field';
import { Columns2Icon } from './work-icons';
import styles from './work-frame.module.css';

const VIEWS = [
  { id: 'arvore', label: 'Árvore', Icon: LayersIcon },
  { id: 'lista', label: 'Lista', Icon: ListIcon },
  { id: 'quadro', label: 'Quadro', Icon: Columns2Icon },
] as const;

const STATES: ReadonlyArray<{ id: WorkState; label: string }> = [
  { id: 'andamento', label: 'Em andamento' },
  { id: 'rascunhos', label: 'Rascunhos' },
  { id: 'arquivadas', label: 'Arquivadas' },
  { id: 'todas', label: 'Todas' },
];

const LEVELS = [
  { value: 'specs', label: 'Specs' },
  { value: 'historias', label: 'Histórias' },
  { value: 'tarefas', label: 'Tarefas' },
];

interface WorkControlsProps {
  params: WorkParams;
  counts: Record<WorkState, number>;
  onSearch: (text: string) => void;
  /** Se alguma spec tem histórias; sem isso, o nível Histórias não é oferecido. */
  withStories?: boolean;
}

/** Vista, nível e busca numa linha, estado e pendência na outra do Trabalho; cada um troca o endereço e guarda os outros filtros. */
export function WorkControls({ params, counts, onSearch, withStories = false }: WorkControlsProps) {
  const go = (over: Partial<WorkParams>) => {
    navigate(workHref({ ...params, ...over }));
  };
  return (
    <>
      <div className={styles.bar}>
        <div className={styles.viewField}>
          <span aria-hidden="true" className={styles.viewLegend}>Vista</span>
          <nav aria-label="Vista" className={styles.seg}>
            {VIEWS.map(({ id, label, Icon }) => (
              <a key={id} href={workHref({ ...params, view: id })} onClick={onLinkClick} aria-current={params.view === id ? 'page' : undefined}>
                <Icon size={16} />
                {label}
              </a>
            ))}
          </nav>
        </div>
        <SegmentedField
          label="Nível"
          options={LEVELS.filter(({ value }) => value !== 'historias' || withStories || params.level === 'historias')}
          value={params.level}
          onChange={(value) => {
            go({ level: WORK_LEVELS.find((level) => level === value) });
          }}
        />
        <div className={styles.find}>
          <TextField
            label="Buscar"
            aria-label="Buscar por ID ou título"
            placeholder="Buscar por ID ou título"
            type="search"
            value={params.search}
            onChange={(event) => {
              onSearch(event.target.value);
            }}
          />
        </div>
      </div>
      <div className={styles.states}>
        <div role="group" aria-label="Estado" className={styles.chips}>
          {STATES.map(({ id, label }) => (
            <Button
              key={id}
              variant="ghost"
              className={styles.chip}
              aria-pressed={params.state === id}
              onClick={() => {
                go({ state: id });
              }}
            >
              {`${label} (${String(counts[id])})`}
            </Button>
          ))}
        </div>
        <Switch
          label="Com pendência"
          checked={params.pending}
          onCheckedChange={(checked) => {
            go({ pending: checked });
          }}
        />
      </div>
      {params.search.trim() !== '' ? <p className={styles.hint}>Busca em todos os estados</p> : null}
    </>
  );
}
