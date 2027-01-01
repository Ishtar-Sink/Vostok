import type { BreadcrumbItem } from '../ui/breadcrumbs/breadcrumbs.types';
import type { Route } from '../shared/router';
import { taskPath, workHref } from '../shared/work-address';
import type { LevelId } from '../shared/work-item/level-chip';

export interface LineageSpec {
  meta: { id: string; parent?: string };
}

export interface LineageItem extends BreadcrumbItem {
  level?: LevelId;
}

const HOME: LineageItem = { id: 'home', label: 'Início', href: '/' };
const WORK: LineageItem = { id: 'work', label: 'Trabalho', href: workHref() };

const current = (item: LineageItem): LineageItem => ({ ...item, href: undefined });

const LIST_LABELS = { specs: 'Specs', tasks: 'Tarefas', documents: 'Documentos' } as const;

function parentOf(specId: string, specs: readonly LineageSpec[]): string | undefined {
  return specs.find((spec) => spec.meta.id === specId)?.meta.parent;
}

function projectLink(specId: string, specs: readonly LineageSpec[]): LineageItem[] {
  const parent = parentOf(specId, specs);
  return parent ? [{ id: parent, label: parent, href: `/projetos/${parent}`, level: 'project' }] : [];
}

function specItems(id: string, view: 'documento' | 'plano', specs: readonly LineageSpec[]): LineageItem[] {
  const isPlan = view === 'plano';
  const spec: LineageItem = { id, label: id, href: isPlan ? `/specs/${id}` : undefined, level: 'spec' };
  const plan: LineageItem[] = isPlan ? [{ id: `${id}-plano`, label: 'Plano' }] : [];
  return [HOME, WORK, ...projectLink(id, specs), spec, ...plan];
}

/** O item de dentro de uma spec, com o caminho até ele. */
function insideSpec(spec: string, id: string, level: LevelId, specs: readonly LineageSpec[]): LineageItem[] {
  return [HOME, WORK, ...projectLink(spec, specs), { id: spec, label: spec, href: `/specs/${spec}`, level: 'spec' }, { id: `${spec}/${id}`, label: id, level }];
}

/** A trilha da tarefa, agora com link, mais a subtarefa. */
function subtaskItems({ spec, task, subtask }: Extract<Route, { page: 'subtask' }>, specs: readonly LineageSpec[]): LineageItem[] {
  const items = lineageItems({ page: 'task', spec, task }, specs);
  const parent = { ...items[items.length - 1], href: taskPath(spec ?? task, task) };
  return [...items.slice(0, -1), parent, { id: `${task}/${subtask}`, label: subtask, level: 'subtask' }];
}

/** Trilha de linhagem da rota: de Início e Trabalho até o item atual, que é o único sem link. */
export function lineageItems(route: Route, specs: readonly LineageSpec[]): LineageItem[] {
  switch (route.page) {
    case 'dashboard':
      return [current(HOME)];
    case 'settings':
      return [{ id: 'settings', label: 'Configurações' }];
    case 'missing':
      return [HOME, { id: 'missing', label: 'Não encontrada' }];
    case 'conference':
      return [HOME, { id: 'conference', label: 'Conferir' }];
    case 'questions':
      return [HOME, { id: 'questions', label: `Refinar ${route.scope}` }];
    case 'projects':
    case 'work':
      return [HOME, current(WORK)];
    case 'specs':
    case 'tasks':
    case 'documents':
      return [HOME, WORK, { id: route.page, label: LIST_LABELS[route.page] }];
    case 'project':
      return [HOME, WORK, { id: route.id, label: route.id, level: 'project' }];
    case 'spec':
      return specItems(route.id, route.view, specs);
    case 'story':
      return insideSpec(route.spec, route.story, 'story', specs);
    case 'task':
      if (route.spec === null) return [HOME, WORK, { id: route.task, label: route.task, level: 'task' }];
      return insideSpec(route.spec, route.task, 'task', specs);
    case 'subtask':
      return subtaskItems(route, specs);
  }
}
