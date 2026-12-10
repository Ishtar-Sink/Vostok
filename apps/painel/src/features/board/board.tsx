import { Fragment, useState, type ReactNode } from 'react';
import { listOf, type TaskSummary } from '../../shared/api';
import { onLinkClick } from '../../shared/router';
import { BOARD_SECTIONS, isClosedTask, statusLabel, statusTone } from '../../shared/status';
import { Badge } from '../../ui/badge/badge';
import { Button } from '../../ui/button/button';
import { CardLink } from '../../ui/card-link/card-link';
import { EmptyState } from '../../ui/empty-state/empty-state';
import { ChevronDownIcon, ChevronRightIcon, InfoIcon, SettingsIcon } from '../../ui/icons';
import { MultiSelect } from '../../ui/multi-select/multi-select';
import { Popover } from '../../ui/popover/popover';
import { LevelChip } from '../../shared/work-item/level-chip';
import { ProgressRing } from '../../shared/work-item/progress-ring';
import { statusIcon } from '../work/work-icons';
import styles from './board.module.css';

/** Cor de status das colunas do fluxo; as de entrada (para aprovar e aprovadas) ficam sem cor. */
const COLUMN_TONE: Record<string, 'info' | 'accent' | 'warning' | 'success' | 'danger'> = { ready: 'success', queued: 'info', running: 'info', awaiting_review: 'warning', executed: 'success', validating: 'accent', blocked: 'warning', done: 'success', cancelled: 'danger' };

export interface BoardTask extends TaskSummary {
  spec: string;
}

export type BoardView = 'lista' | 'blocos';
export type BoardGroup = 'etapa' | 'spec' | 'onda';
export type BoardOrder = 'numero' | 'spec' | 'onda';

const taskNumber = (id: string) => Number(id.replace(/\D/g, ''));
const waveNumber = (wave: string) => (wave === '' ? Infinity : Number(wave));
const compareNumbers = (a: number, b: number) => (a === b ? 0 : a < b ? -1 : 1);

/** Cópia dos cartões na ordem pedida; o critério principal desempata pelos seguintes. */
function sortCards(cards: BoardTask[], order: BoardOrder): BoardTask[] {
  const byNumber = (a: BoardTask, b: BoardTask) => taskNumber(a.id) - taskNumber(b.id);
  const bySpec = (a: BoardTask, b: BoardTask) => a.spec.localeCompare(b.spec);
  const byWave = (a: BoardTask, b: BoardTask) => compareNumbers(waveNumber(a.wave), waveNumber(b.wave));
  const criteria = { numero: [byNumber, bySpec], spec: [bySpec, byNumber], onda: [byWave, bySpec, byNumber] }[order];
  return [...cards].sort((a, b) => criteria.reduce((result, compare) => result || compare(a, b), 0));
}

const ACTIVE_SECTIONS = ['queued', 'running', 'awaiting_review', 'executed', 'validating', 'blocked'];
const BOARD_BLOCKS: { id: string; label: string; sections: string[] }[] = [
  { id: 'agora', label: 'Agora', sections: ['queued', 'running', 'awaiting_review', 'executed', 'validating', 'blocked'] },
  { id: 'a-seguir', label: 'A seguir', sections: ['pending', 'approved', 'ready'] },
  { id: 'concluidas', label: 'Concluídas', sections: ['done', 'cancelled'] },
];
const SECTIONS_KEY = 'vostok.quadro.raias';
const DIRECTION_KEY = 'vostok.quadro.sentido';

const SECTION_OPTIONS = BOARD_SECTIONS.map((section) => ({ value: section.id, label: section.label }));
const SECTION_SHORTCUTS = [{ label: 'Ativas', values: ACTIVE_SECTIONS }, { label: 'Todas', values: BOARD_SECTIONS.map((section) => section.id) }];

function summarySections(visible: string[]): string {
  if (visible.length === 0) return 'Nenhuma';
  if (visible.length === BOARD_SECTIONS.length) return 'Todas';
  const active = visible.length === ACTIVE_SECTIONS.length && ACTIVE_SECTIONS.every((id) => visible.includes(id));
  return active ? 'Ativas' : `${visible.length} de ${BOARD_SECTIONS.length}`;
}

type Direction = 'invertido' | 'fluxo';

function readSections(): string[] {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(SECTIONS_KEY) ?? 'null');
    return Array.isArray(stored) ? BOARD_SECTIONS.map((section) => section.id).filter((id) => stored.includes(id)) : ACTIVE_SECTIONS;
  } catch {
    return ACTIVE_SECTIONS;
  }
}

function readDirection(): Direction {
  try {
    return localStorage.getItem(DIRECTION_KEY) === 'fluxo' ? 'fluxo' : 'invertido';
  } catch {
    return 'invertido';
  }
}

function saveChoice(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // sem armazenamento disponível, a escolha vale só até recarregar
  }
}

interface StripItem {
  key: string;
  label: string;
  count: number;
  selector: string;
}

/** Faixa fixa com a contagem de cada raia ou grupo; o clique rola até ele. */
function CountStrip({ items }: { items: StripItem[] }) {
  return (
    <nav aria-label="Contagem do quadro" className={styles.strip}>
      {items.map((item) => (
        <Button key={item.key} variant="ghost" onClick={() => document.querySelector(item.selector)?.scrollIntoView({ block: 'start', behavior: 'smooth' })}>
          {item.label}
          <Badge tone="neutral">{item.count}</Badge>
        </Button>
      ))}
    </nav>
  );
}

interface CardGroup {
  key: string;
  name: string;
  cards: BoardTask[];
}

/** Grupos por spec ou por onda, na ordem natural da chave. */
function groupCards(tasks: BoardTask[], group: 'spec' | 'onda'): CardGroup[] {
  const groups = new Map<string, CardGroup>();
  for (const task of tasks) {
    const key = group === 'spec' ? task.spec : task.wave;
    const name = group === 'spec' ? task.spec : key ? `Onda ${key}` : 'Sem onda';
    const entry = groups.get(key) ?? { key, name, cards: [] };
    entry.cards.push(task);
    groups.set(key, entry);
  }
  return [...groups.values()].sort((a, b) => (group === 'spec' ? a.key.localeCompare(b.key) : compareNumbers(waveNumber(a.key), waveNumber(b.key))));
}

interface WaveGroup {
  spec: string;
  wave: string;
  cards: BoardTask[];
}

/** Cartões aprovados por spec e onda, na ordem das ondas. */
function waveGroups(cards: BoardTask[]): WaveGroup[] {
  const groups = new Map<string, WaveGroup>();
  for (const task of cards) {
    const key = `${task.spec}/${task.wave}`;
    const group = groups.get(key) ?? { spec: task.spec, wave: task.wave, cards: [] };
    group.cards.push(task);
    groups.set(key, group);
  }
  return [...groups.values()].sort((a, b) => a.spec.localeCompare(b.spec) || Number(a.wave === '') - Number(b.wave === '') || Number(a.wave) - Number(b.wave));
}

/** Quadro kanban só de leitura: uma seção por etapa do fluxo da tarefa; as aprovadas ficam agrupadas por onda. */
export function Board({ tasks, showSpec = false, group = 'etapa', order = 'numero', view = 'lista', options }: { tasks: BoardTask[]; showSpec?: boolean; group?: BoardGroup; order?: BoardOrder; view?: BoardView; options?: ReactNode }) {
  const closed = new Set(tasks.filter((task) => isClosedTask(task.status)).map((task) => `${task.spec}/${task.id}`));
  const isReady = (task: BoardTask) => task.status === 'approved' && listOf(task.depends_on).every((dep) => closed.has(`${task.spec}/${dep}`));
  const running = (group: WaveGroup) => tasks.some((task) => task.spec === group.spec && task.wave === group.wave && ['queued', 'in_progress', 'awaiting_review', 'executed', 'validating'].includes(task.status));
  const inSection = (task: BoardTask, id: string) => (id === 'ready' ? isReady(task) : id === 'approved' ? !isReady(task) : true);
  const [doneOpen, setDoneOpen] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null);
  const [visible, setVisible] = useState(readSections);
  const [direction, setDirection] = useState(readDirection);
  const chooseSections = (ids: string[]) => {
    setVisible(ids);
    saveChoice(SECTIONS_KEY, JSON.stringify(ids));
  };
  const toggleDirection = () => {
    const next = direction === 'invertido' ? 'fluxo' : 'invertido';
    setDirection(next);
    saveChoice(DIRECTION_KEY, next);
  };

  const showStatus = group !== 'etapa';
  const renderCard = (task: BoardTask) => {
    const deps = listOf(task.depends_on);
    const pendingDeps = deps.filter((dep) => !closed.has(`${task.spec}/${dep}`));
    const waitingOn = listOf(task.waiting_on ?? '');
    const closesAfter = listOf(task.closes_after ?? '').filter((id) => !closed.has(`${task.spec}/${id}`));
    const facts = [task.profile, task.persona].filter(Boolean);
    const pendingReviews = task.pending_reviews ?? 0;
    return (
      <li key={`${task.spec}/${task.id}`} className={styles.cardItem}>
        <CardLink href={`/tarefas/${task.spec}/${task.id}${pendingReviews > 0 ? '#evidencias' : ''}`} onClick={onLinkClick}>
          <span className={styles.cardBody}>
          <span className={styles.cardTop}>
            <LevelChip level="task" />
            <span className={styles.id}>{task.id}</span>
            {task.wave ? <span className={styles.wave}>onda {task.wave}</span> : null}
            {showStatus ? <Badge tone={statusTone(task.status)}>{statusLabel(task.status)}</Badge> : null}
            {pendingReviews > 0 ? <Badge tone="warning">{`${pendingReviews} a conferir`}</Badge> : null}
            <ProgressRing done={task.status === 'done' ? 1 : 0} total={1} blocked={task.status === 'blocked'} />
          </span>
          <span className={styles.title}>{task.title}</span>
          {showSpec ? <span className={styles.facts}>em {task.spec}</span> : null}
          {facts.length > 0 ? <span className={styles.facts}>{facts.join(' · ')}</span> : null}
          {waitingOn.length > 0 ? <Badge tone="warning" className={styles.waiting}>{`Espera ${waitingOn.join(', ')}${task.waiting_reason ? `: ${task.waiting_reason}` : ''}`}</Badge> : null}
          {closesAfter.map((id) => <Badge key={id} tone="neutral" className={styles.closesAfter}>{`Fecha depois de ${id}`}</Badge>)}
          {!isClosedTask(task.status) && pendingDeps.length > 0 ? <Badge tone="neutral" className={styles.dependsOn}>Depende de {pendingDeps.join(', ')}</Badge> : null}
          </span>
        </CardLink>
      </li>
    );
  };

  const stageFilter = <MultiSelect label="Etapas" options={SECTION_OPTIONS} selected={visible} onChange={chooseSections} summary={summarySections(visible)} shortcuts={SECTION_SHORTCUTS} className={styles.stageFilter} />;
  const orderToggle = <Button variant="secondary" aria-pressed={direction === 'fluxo'} onClick={toggleDirection}>Ordem do fluxo</Button>;
  const toolbar = (inside: ReactNode) => (
    <div className={styles.boardControls}>
      <Button variant="secondary" icon={<SettingsIcon />} ref={setAnchor} aria-expanded={menuOpen} onClick={() => setMenuOpen((value) => !value)}>Opções do quadro</Button>
      <Popover open={menuOpen} onClose={() => setMenuOpen(false)} label="Opções do quadro" anchor={anchor} placement="bottom-start">
        <div className={styles.menu}>{options}{inside}</div>
      </Popover>
    </div>
  );
  const note = <p className={styles.note}><InfoIcon size={16} aria-hidden="true" /> O quadro só lê: o status é da CLI, por isso não há arrastar.</p>;

  if (group !== 'etapa') {
    const groups = groupCards(tasks, group);
    return (
      <div className={styles.board}>
        {toolbar(null)}
        {note}
        <CountStrip items={groups.map((entry) => ({ key: entry.key, label: entry.name, count: entry.cards.length, selector: `section[data-group="${entry.key}"]` }))} />
        {groups.map((entry) => (
          <section key={entry.key} className={styles.column} data-group={entry.key} aria-labelledby={`grp-${entry.key}`}>
            <header className={styles.columnHeader}>
              <h3 id={`grp-${entry.key}`}>{entry.name}</h3>
              <Badge tone="neutral">{entry.cards.length}</Badge>
            </header>
            <ul className={styles.cards}>{sortCards(entry.cards, order).map(renderCard)}</ul>
          </section>
        ))}
        {tasks.length === 0 ? <p className={styles.empty}>Nenhuma</p> : null}
      </div>
    );
  }

  const sectionCards = (column: (typeof BOARD_SECTIONS)[number]) => sortCards(tasks.filter((task) => column.statuses.includes(task.status) && inSection(task, column.id)), order);
  const shown = (direction === 'invertido' ? [...BOARD_SECTIONS].reverse() : BOARD_SECTIONS).filter((column) => visible.includes(column.id));

  const columnIcon = (column: (typeof BOARD_SECTIONS)[number]) => {
    const Icon = statusIcon(column.statuses[0]);
    return <span className={styles.columnIcon} data-tone={COLUMN_TONE[column.id]} aria-hidden="true"><Icon size={16} aria-hidden="true" /></span>;
  };

  const renderSection = (column: (typeof BOARD_SECTIONS)[number]) => {
    const cards = sectionCards(column);
    return (
      <section key={column.id} className={styles.column} data-column={column.id} aria-labelledby={`col-${column.id}`}>
        <header className={styles.columnHeader}>
          <h3 id={`col-${column.id}`}>
            {column.id === 'done' && cards.length > 0 ? (
              <Button variant="ghost" aria-expanded={doneOpen} icon={doneOpen ? <ChevronDownIcon /> : <ChevronRightIcon />} onClick={() => setDoneOpen((open) => !open)}>
                {columnIcon(column)}
                {column.label}
              </Button>
            ) : (
              <>
                {columnIcon(column)}
                {column.label}
              </>
            )}
          </h3>
          <Badge tone="neutral">{cards.length}</Badge>
        </header>
        {column.id === 'done' && cards.length > 0 && !doneOpen ? null : (
          <ul className={styles.cards}>
            {column.id === 'approved' || column.id === 'ready'
              ? waveGroups(cards).map((group) => {
                  const name = `${showSpec ? `${group.spec} · ` : ''}${group.wave ? `Onda ${group.wave}` : 'Sem onda'}`;
                  return (
                    <li key={`${group.spec}/${group.wave}`}>
                      <div role="group" aria-label={name} className={styles.waveGroup}>
                        <div className={styles.waveHeader}>
                          <span className={styles.waveTitle}>{name}</span>
                          {group.wave && running(group) ? <Badge tone="info">em execução</Badge> : null}
                        </div>
                        <ul className={styles.cards}>{group.cards.map(renderCard)}</ul>
                      </div>
                    </li>
                  );
                })
              : cards.map(renderCard)}
            {cards.length === 0 ? <li className={styles.empty}>Nenhuma</li> : null}
          </ul>
        )}
      </section>
    );
  };

  if (view === 'blocos') {
    const blocks = BOARD_BLOCKS.map((block) => ({ ...block, columns: BOARD_SECTIONS.filter((column) => block.sections.includes(column.id) && visible.includes(column.id)) })).filter((block) => block.columns.length > 0);
    return (
      <div className={styles.board}>
        {toolbar(stageFilter)}
        {note}
        {blocks.length === 0 ? (
          <EmptyState title="Nenhuma raia selecionada" description="Escolha ao menos um status para ver as tarefas." action={<Button variant="secondary" onClick={() => chooseSections(ACTIVE_SECTIONS)}>Voltar às raias ativas</Button>} />
        ) : (
          <CountStrip items={blocks.flatMap((block) => block.columns).map((column) => ({ key: column.id, label: column.label, count: sectionCards(column).length, selector: `section[data-column="${column.id}"]` }))} />
        )}
        {blocks.map((block) =>
          block.id === 'concluidas' ? (
            <Fragment key={block.id}>{block.columns.map(renderSection)}</Fragment>
          ) : (
            <section key={block.id} className={styles.block} data-block={block.id} aria-labelledby={`blk-${block.id}`}>
              <header className={styles.blockHeader}>
                <h2 id={`blk-${block.id}`}>{block.label}</h2>
                <Badge tone="neutral">{block.columns.reduce((sum, column) => sum + sectionCards(column).length, 0)}</Badge>
              </header>
              {block.columns.map(renderSection)}
            </section>
          ),
        )}
      </div>
    );
  }

  return (
      <div className={styles.board}>
        {toolbar(<>{stageFilter}{orderToggle}</>)}
        {note}
        {shown.length === 0 ? (
          <EmptyState title="Nenhuma raia selecionada" description="Escolha ao menos um status para ver as tarefas." action={<Button variant="secondary" onClick={() => chooseSections(ACTIVE_SECTIONS)}>Voltar às raias ativas</Button>} />
        ) : (
          <CountStrip items={shown.map((column) => ({ key: column.id, label: column.label, count: sectionCards(column).length, selector: `section[data-column="${column.id}"]` }))} />
        )}
        <div className={styles.lanes}>{shown.map(renderSection)}</div>
      </div>
  );
}
