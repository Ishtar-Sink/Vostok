import { formatDate, type ArchivedSpec, type OpenSpec, type Overview, type ProjectSummary, type SpecMeta, type TaskSummary } from '../../shared/api';
import { countedTasks, statusLabel, statusTone } from '../../shared/status';
import type { BadgeTone } from '../../ui/badge/badge';
import { byStatusText, projectStatusLabel, projectStatusTone } from '../projects/project-status';

export type WorkState = 'ativas' | 'arquivadas' | 'canceladas' | 'todas';
export type WorkLevel = 'project' | 'spec' | 'task';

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
}

export interface Work {
  roots: WorkRow[];
  childrenOf: (key: string) => WorkRow[];
  list: WorkRow[];
}

const TYPE_LABELS: Record<string, string> = { feature: 'Recurso', improvement: 'Melhoria', fix: 'Correção', study: 'Estudo', analysis: 'Análise' };

type SpecKind = 'open' | 'archived' | 'cancelled';

interface SpecEntry {
  kind: SpecKind;
  meta: SpecMeta;
  tasks: TaskSummary[];
  done: number;
  total: number;
}

const ALLOWED_KINDS: Record<WorkState, SpecKind[]> = {
  ativas: ['open'],
  arquivadas: ['archived'],
  canceladas: ['cancelled'],
  todas: ['open', 'archived', 'cancelled'],
};

const openEntry = (spec: OpenSpec): SpecEntry => {
  const counted = countedTasks(spec.tasks);
  return { kind: 'open', meta: spec.meta, tasks: spec.tasks, done: counted.filter((task) => task.status === 'done').length, total: counted.length };
};

const closedEntry = (spec: ArchivedSpec): SpecEntry => ({
  kind: spec.meta.status === 'cancelled' ? 'cancelled' : 'archived',
  meta: spec.meta,
  tasks: [],
  done: spec.tasks_done ?? spec.tasks_total,
  total: spec.tasks_total,
});

function specRow(entry: SpecEntry, depth: number): WorkRow {
  const { meta } = entry;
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
    hasChildren: entry.tasks.length > 0,
  };
}

function taskRow(spec: string, task: TaskSummary, depth: number): WorkRow {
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
    hasChildren: false,
  };
}

/** Árvore e lista do trabalho a partir dos projetos e das specs, já filtradas pelo estado. */
export function buildWork(projects: ProjectSummary[] | undefined, overview: Partial<Overview>, state: WorkState): Work {
  const allowed = ALLOWED_KINDS[state];
  const entries = [...(overview.specs ?? []).map(openEntry), ...(overview.archived ?? []).map(closedEntry)];
  const visibleSpecs = entries.filter((entry) => allowed.includes(entry.kind));
  const projectIds = new Set((projects ?? []).map((project) => project.id));
  const specsOf = (projectId: string) => visibleSpecs.filter((entry) => entry.meta.parent === projectId);

  const visibleProjects = (projects ?? []).filter((project) => {
    if (state === 'canceladas') return false;
    if (state === 'ativas') return !project.archived;
    if (state === 'arquivadas') return project.archived || specsOf(project.id).length > 0;
    return true;
  });

  const projectRow = (project: ProjectSummary): WorkRow => ({
    key: project.id,
    level: 'project',
    id: project.id,
    title: project.title,
    detail: [`${String(project.specs_total)} specs`, byStatusText(project.by_status)],
    status: project.status,
    statusLabel: projectStatusLabel(project.status),
    tone: projectStatusTone(project.status),
    parent: null,
    done: project.tasks_done,
    total: project.tasks_total,
    href: `/projetos/${project.id}`,
    depth: 0,
    hasChildren: specsOf(project.id).length > 0,
  });

  const loose = visibleSpecs.filter((entry) => !entry.meta.parent || !projectIds.has(entry.meta.parent) || state === 'canceladas');
  const roots = [...visibleProjects.map(projectRow), ...loose.map((entry) => specRow(entry, 0))];

  const childrenOf = (key: string): WorkRow[] => {
    if (projectIds.has(key)) return specsOf(key).map((entry) => specRow(entry, 1));
    const spec = visibleSpecs.find((entry) => entry.meta.id === key);
    return spec ? spec.tasks.map((task) => taskRow(key, task, 2)) : [];
  };

  const withTasks = visibleSpecs.filter((entry) => entry.tasks.length > 0);
  const list = [
    ...visibleProjects.map(projectRow),
    ...visibleSpecs.map((entry) => specRow(entry, 0)),
    ...withTasks.flatMap((entry) => entry.tasks.map((task) => taskRow(entry.meta.id, task, 0))),
  ];
  return { roots, childrenOf, list };
}

/** Contagem de cada estado da árvore: projetos e specs juntos, com as specs arquivadas em "Arquivadas". */
export function treeCounts(projects: ProjectSummary[] | undefined, overview: Partial<Overview>): Record<'ativas' | 'arquivadas' | 'todas', number> {
  const list = projects ?? [];
  const closed = overview.archived ?? [];
  const archivedProjects = list.filter((project) => project.archived).length;
  const archivedSpecs = closed.filter((spec) => spec.meta.status !== 'cancelled').length;
  const openSpecs = (overview.specs ?? []).length;
  return {
    ativas: list.length - archivedProjects + openSpecs,
    arquivadas: archivedProjects + archivedSpecs,
    todas: list.length + openSpecs + closed.length,
  };
}
