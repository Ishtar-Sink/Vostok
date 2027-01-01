import { formatDate, type ArchivedSpec, type OpenSpec, type Overview, type ProjectSummary, type SpecMeta, type SubtaskCount, type TaskSummary } from '../../shared/api';
import { pendencyTone, specPendency, taskAction, taskPendency, type ActionTone, type Pendency, type TaskAction } from '../../shared/attention';
import type { StorySummary } from '../../shared/story-api';
import type { WorkParams, WorkState } from '../../shared/work-address';
import { countedTasks, statusLabel, statusTone } from '../../shared/status';
import type { BadgeTone } from '../../ui/badge/badge';
import { byStatusText, projectBadge, projectPhase, specsDone, type ProjectPhase } from '../projects/project-status';
import { awaitingAccept, looseTasks, shownStories, storyRow } from './work-stories';
import { hasSubtasks } from './work-subtasks';
import { groupByWave, waveNumber, type WaveGroup } from './work-waves';

export type WorkLevel = 'project' | 'wave' | 'spec' | 'story' | 'task' | 'subtask';

export const NO_PROJECT_KEY = 'sem-projeto';
export const QUICK_KEY = 'tarefas-avulsas';

/** Linhas só de rótulo: o grupo "Specs sem projeto" e a onda. Sem selo, pendência nem Abrir. */
export const isHeading = (row: WorkRow): boolean => row.group === true || row.level === 'wave';

export interface WorkRow {
  key: string;
  level: WorkLevel;
  id: string;
  title: string;
  /** Partes da linha apagada sob o título. */
  detail: string[];
  status: string;
  statusLabel: string;
  tone: BadgeTone;
  parent: string | null;
  done: number;
  total: number;
  href: string;
  depth: number;
  hasChildren: boolean;
  archived: boolean;
  pendency: string;
  /** Cor da pendência da spec: vermelha no bloqueio, roxa no que espera o usuário, apagada no resto; só a linha de spec a tem. */
  pendencyTone?: ActionTone;
  /** A ação da tarefa (texto e cor da aba Tarefas e do Quadro); só a linha de tarefa a tem. */
  action?: TaskAction;
  /** ID da história da tarefa; só a linha de tarefa o tem. */
  story?: string;
  /** Progresso das subtarefas; ausente na tarefa sem elas. */
  subtasks?: SubtaskCount;
  /** A linha "Specs sem projeto" da Árvore, com `total` igual ao número de specs; sem status, pendência nem Abrir. */
  group?: true;
  wave: string;
  persona: string;
}

export interface Work {
  roots: WorkRow[];
  childrenOf: (key: string) => WorkRow[];
  /** Uma linha por item do nível escolhido, na ordem das specs. */
  list: WorkRow[];
  /** As avulsas filtradas, mostradas à parte na Lista e no Quadro. */
  quick?: WorkRow[];
  specs: number;
  tasks: number;
}

const TYPE_LABELS: Record<string, string> = { feature: 'Recurso', improvement: 'Melhoria', fix: 'Correção', study: 'Estudo', analysis: 'Análise' };

const countText = (count: number, one: string, many: string) => `${String(count)} ${count === 1 ? one : many}`;

/** O que a coluna Progresso escreve ao lado do anel: "8 de 16 specs" ou "sem specs" no projeto, "N de M specs" na onda, "0 de 7 tarefas" ou "sem tarefas" na spec e na história, "N specs" ou "N tarefas" no grupo e nada na tarefa, em que o total é ela mesma. */
export function progressText(row: WorkRow): string {
  if (row.group) return row.key === QUICK_KEY ? countText(row.total, 'tarefa', 'tarefas') : countText(row.total, 'spec', 'specs');
  if (row.level === 'task') return '';
  if (row.level === 'project' || row.level === 'wave') return row.total === 0 ? 'sem specs' : `${String(row.done)} de ${countText(row.total, 'spec', 'specs')}`;
  return row.total === 0 ? 'sem tarefas' : `${String(row.done)} de ${countText(row.total, 'tarefa', 'tarefas')}`;
}

export const MAX_ROWS = 300;
export type SortKey = 'wave' | 'persona';
export interface SortState {
  key: SortKey;
  direction: 'ascending' | 'descending';
}

export function sortRows(rows: WorkRow[], sort: SortState | null): WorkRow[] {
  if (!sort) return rows;
  const factor = sort.direction === 'ascending' ? 1 : -1;
  const empty = (row: WorkRow) => sort.key === 'wave' && row.wave === '';
  return [...rows].sort((a, b) => {
    if (empty(a) !== empty(b)) return empty(a) ? 1 : -1;
    if (sort.key === 'wave') return (Number(a.wave) - Number(b.wave)) * factor;
    return a.persona.localeCompare(b.persona, 'pt-BR') * factor;
  });
}

type SpecKind = 'open' | 'draft' | 'archived';

interface SpecEntry {
  kind: SpecKind;
  open?: OpenSpec;
  meta: SpecMeta;
  tasks: TaskSummary[];
  stories: StorySummary[];
  done: number;
  total: number;
}

const ALLOWED_KINDS: Record<Exclude<WorkState, 'andamento'>, SpecKind[]> = {
  rascunhos: ['draft'],
  arquivadas: ['archived'],
  todas: ['open', 'draft', 'archived'],
};

const openEntry = (spec: OpenSpec): SpecEntry => {
  const counted = countedTasks(spec.tasks);
  return {
    kind: spec.meta.status === 'draft' ? 'draft' : 'open',
    open: spec,
    meta: spec.meta,
    tasks: spec.tasks,
    stories: spec.stories ?? [],
    done: counted.filter((task) => task.status === 'done').length,
    total: counted.length,
  };
};

const closedEntry = (spec: ArchivedSpec): SpecEntry => ({
  kind: 'archived',
  meta: spec.meta,
  tasks: spec.tasks ?? [],
  stories: spec.stories ?? [],
  done: spec.tasks_done ?? spec.tasks_total,
  total: spec.tasks_total,
});

type Phases = ReadonlyMap<string, ProjectPhase>;

const phasesOf = (projects: ProjectSummary[] | undefined): Phases => new Map((projects ?? []).map((project) => [project.id, projectPhase(project)]));

/** Em andamento: o que falta nas specs sem projeto e nas dos projetos em andamento, com os rascunhos só destes; ficam de fora a arquivada, a cancelada e tudo do projeto pausado (RF-03, RF-05, RN-06). */
function inProgress(entry: SpecEntry, phases: Phases): boolean {
  if (entry.kind === 'archived') return false;
  const phase = phases.get(entry.meta.parent ?? '');
  if (phase === 'paused') return false;
  return entry.kind === 'open' || phase === 'running';
}

const inState = (state: WorkState, entry: SpecEntry, phases: Phases): boolean =>
  state === 'andamento' ? inProgress(entry, phases) : ALLOWED_KINDS[state].includes(entry.kind);

const entriesOf = (overview: Partial<Overview>): SpecEntry[] => [...(overview.specs ?? []).map(openEntry), ...(overview.archived ?? []).map(closedEntry)];

function specRow(entry: SpecEntry, depth: number): WorkRow {
  const { meta } = entry;
  const pending = entry.open ? specPendency(entry.open) : null;
  return {
    key: meta.id,
    level: 'spec',
    id: meta.id,
    title: meta.title,
    detail: [TYPE_LABELS[meta.type] ?? (meta.type || '—'), `atualizada ${formatDate(meta.updated_at)}`],
    status: meta.status,
    statusLabel: statusLabel(meta.status),
    tone: statusTone(meta.status),
    parent: meta.parent ?? null,
    done: entry.done,
    total: entry.total,
    href: `/specs/${meta.id}`,
    depth,
    hasChildren: entry.tasks.length + entry.stories.length > 0,
    archived: entry.kind === 'archived',
    pendency: pending?.text ?? '',
    pendencyTone: pendencyTone(pending?.kind ?? null),
    wave: '',
    persona: '',
  };
}

/** Linha de uma tarefa, a mesma no Trabalho e na aba Tarefas. */
export function taskRow(spec: string, task: TaskSummary, depth: number, archived = false): WorkRow {
  return {
    key: `${spec}/${task.id}`,
    level: 'task',
    id: task.id,
    title: task.title,
    detail: task.wave ? [`onda ${task.wave}`] : [],
    status: task.status,
    statusLabel: statusLabel(task.status),
    tone: statusTone(task.status),
    parent: spec,
    done: task.status === 'done' ? 1 : 0,
    total: 1,
    href: `/tarefas/${spec}/${task.id}`,
    depth,
    hasChildren: hasSubtasks(task.subtasks),
    archived,
    pendency: taskPendency(task)?.text ?? '',
    action: taskAction(task),
    story: task.story,
    subtasks: task.subtasks,
    wave: task.wave,
    persona: task.persona,
  };
}

const USER_KINDS: readonly string[] = ['blocked', 'review', 'approval'];
export const waitsForUser = (pendency: Pendency | null) => pendency !== null && USER_KINDS.includes(pendency.kind);
export const plain = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
export const hits = (query: string, id: string, title: string) => plain(`${id} ${title}`).includes(query);

/** As tarefas que a busca acha: pelo ID, pelo título ou pela história delas. */
function searchedTasks(entry: SpecEntry, query: string, storyHit: (story: StorySummary) => boolean): TaskSummary[] {
  const found = new Set(entry.stories.filter(storyHit).map((story) => story.id));
  return entry.tasks.filter((task) => found.has(task.story ?? '') || hits(query, task.id, task.title));
}

function selectSpecs(entries: SpecEntry[], params: WorkParams, phases: Phases): SpecEntry[] {
  const query = plain(params.search.trim());
  return entries.flatMap((entry) => {
    if (query === '' && !inState(params.state, entry, phases)) return [];
    const specHit = query === '' || hits(query, entry.meta.id, entry.meta.title);
    const storyHit = (story: StorySummary) => hits(query, story.id, story.title);
    let tasks = specHit ? entry.tasks : searchedTasks(entry, query, storyHit);
    if (!specHit && tasks.length === 0) return [];
    const awaiting = params.pending && entry.open ? awaitingAccept(entry.stories).filter((story) => specHit || storyHit(story)) : [];
    if (params.pending) {
      tasks = tasks.filter((task) => waitsForUser(taskPendency(task)));
      if (tasks.length + awaiting.length === 0 && !(entry.open && waitsForUser(specPendency(entry.open)))) return [];
    }
    return [{ ...entry, tasks, stories: shownStories(entry.stories, tasks, !specHit || params.pending, awaiting) }];
  });
}

/** Filhas da spec na Árvore: as histórias, na ordem do mapa, e depois as tarefas sem história. */
function specChildren({ meta, tasks, stories, kind }: SpecEntry, depth: number): WorkRow[] {
  const archived = kind === 'archived';
  const storyRows = stories.map((story) => ({ ...storyRow(meta.id, story, depth, archived), hasChildren: tasks.some((task) => task.story === story.id) }));
  return [...storyRows, ...looseTasks(tasks, stories).map((task) => taskRow(meta.id, task, depth, archived))];
}

/** Linhas da spec na Lista e no Quadro; a tarefa diz a história dela, que ali não está logo acima. */
function listRows(entry: SpecEntry, level: WorkParams['level']): WorkRow[] {
  const archived = entry.kind === 'archived';
  if (level === 'specs') return [specRow(entry, 0)];
  if (level === 'historias') return entry.stories.map((story) => storyRow(entry.meta.id, story, 0, archived));
  return entry.tasks.map((task) => {
    const row = taskRow(entry.meta.id, task, 0, archived);
    return task.story ? { ...row, detail: [task.story, ...row.detail] } : row;
  });
}

/** Árvore, lista e contagem do trabalho: o conjunto definido por estado, nível, pendência e busca. */
export function buildWork(projects: ProjectSummary[] | undefined, overview: Partial<Overview>, params: WorkParams): Work {
  const entries = entriesOf(overview);
  const phases = phasesOf(projects);
  const selected = selectSpecs(entries, params, phases);
  const projectIds = new Set((projects ?? []).map((project) => project.id));
  const specsOf = (projectId: string) => selected.filter((entry) => entry.meta.parent === projectId);
  /** Todas as specs do projeto, abertas e arquivadas, para o progresso da onda inteira (RF-09). */
  const allOf = (projectId: string) => entries.filter((entry) => entry.meta.parent === projectId).map((entry) => entry.meta);
  const isWaved = (projectId: string) => projectIds.has(projectId) && allOf(projectId).some((meta) => waveNumber(meta) !== null);
  const wavesOf = (projectId: string) => groupByWave(specsOf(projectId), allOf(projectId));
  const waveRow = (projectId: string, group: WaveGroup<SpecEntry>): WorkRow => ({
    key: `${projectId}/${group.slug}`,
    level: 'wave',
    id: group.title,
    title: group.title,
    detail: [],
    status: '',
    statusLabel: '',
    tone: 'neutral',
    parent: projectId,
    done: group.done,
    total: group.total,
    href: '',
    depth: 1,
    hasChildren: true,
    archived: false,
    pendency: '',
    wave: '',
    persona: '',
  });
  const showsEmpty = params.state === 'andamento' && params.search.trim() === '' && !params.pending;
  const visibleProjects = (projects ?? []).filter((project) => specsOf(project.id).length > 0 || (showsEmpty && phases.get(project.id) === 'running'));

  const projectRow = (project: ProjectSummary): WorkRow => {
    const badge = projectBadge(project);
    return {
      key: project.id,
      level: 'project',
      id: project.id,
      title: project.title,
      detail: [`${String(project.specs_total)} specs`, byStatusText(project.by_status)],
      status: badge.status,
      statusLabel: badge.label,
      tone: badge.tone,
      parent: null,
      done: specsDone(project.by_status),
      total: project.specs_total,
      href: `/projetos/${project.id}`,
      depth: 0,
      hasChildren: specsOf(project.id).length > 0,
      archived: false,
      pendency: '',
      wave: '',
      persona: '',
    };
  };

  const groupRow = (specs: number): WorkRow => ({
    key: NO_PROJECT_KEY,
    level: 'project',
    group: true,
    id: NO_PROJECT_KEY,
    title: 'Specs sem projeto',
    detail: [],
    status: '',
    statusLabel: '',
    tone: 'neutral',
    parent: null,
    done: 0,
    total: specs,
    href: '',
    depth: 0,
    hasChildren: true,
    archived: false,
    pendency: '',
    wave: '',
    persona: '',
  });

  const loose = selected.filter((entry) => !entry.meta.parent || !projectIds.has(entry.meta.parent));
  const roots = [...visibleProjects.map(projectRow), ...(loose.length > 0 ? [groupRow(loose.length)] : [])];

  const childrenOf = (key: string): WorkRow[] => {
    if (key === NO_PROJECT_KEY) return loose.map((entry) => specRow(entry, 1));
    if (projectIds.has(key)) {
      const groups = wavesOf(key);
      return groups.length > 0 ? groups.map((group) => waveRow(key, group)) : specsOf(key).map((entry) => specRow(entry, 1));
    }
    const [projectId = '', slug = ''] = key.split('/');
    const group = projectIds.has(projectId) ? wavesOf(projectId).find((item) => item.slug === slug) : undefined;
    if (group) return group.items.map((entry) => specRow(entry, 2));
    const spec = selected.find((entry) => entry.meta.id === projectId);
    if (!spec) return [];
    const depth = spec.meta.parent && isWaved(spec.meta.parent) ? 3 : 2;
    return slug === '' ? specChildren(spec, depth) : spec.tasks.filter((task) => task.story === slug).map((task) => taskRow(projectId, task, depth + 1, spec.kind === 'archived'));
  };

  const list = selected.flatMap((entry) => listRows(entry, params.level));
  const tasks = selected.reduce((sum, entry) => sum + entry.tasks.length, 0);
  return { roots, childrenOf, list, specs: selected.length, tasks };
}

/** Contagem de specs de cada estado, para os botões de Estado: a mesma regra que `buildWork` usa para escolher as linhas (RF-06). */
export function stateCounts(overview: Partial<Overview>, projects?: ProjectSummary[]): Record<WorkState, number> {
  const entries = entriesOf(overview);
  const phases = phasesOf(projects);
  const count = (state: WorkState) => entries.filter((entry) => inState(state, entry, phases)).length;
  return { andamento: count('andamento'), rascunhos: count('rascunhos'), arquivadas: count('arquivadas'), todas: count('todas') };
}
