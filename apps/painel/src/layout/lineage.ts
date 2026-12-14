import type { BreadcrumbItem } from '../ui/breadcrumbs/breadcrumbs.types';
import type { Route } from '../shared/router';
import type { LevelId } from '../shared/work-item/level-chip';

export interface LineageSpec {
  meta: { id: string; parent?: string };
}

export interface LineageItem extends BreadcrumbItem {
  level?: LevelId;
}

const WORK: LineageItem = { id: 'work', label: 'Trabalho', href: '/projetos' };
const HOME: LineageItem = { id: 'home', label: 'Início', href: '/' };

const LIST_LABELS = { specs: 'Specs', tasks: 'Tarefas', documents: 'Documentos' } as const;

function repoItem(repo: string): LineageItem {
  return { id: 'repo', label: repo, href: '/projetos', level: 'repo' };
}

function parentOf(specId: string, specs: readonly LineageSpec[]): string | undefined {
  return specs.find((spec) => spec.meta.id === specId)?.meta.parent;
}

function projectLink(specId: string, specs: readonly LineageSpec[]): LineageItem[] {
  const parent = parentOf(specId, specs);
  return parent ? [{ id: parent, label: parent, href: `/projetos/${parent}`, level: 'project' }] : [];
}

function specItems(id: string, view: 'documento' | 'plano', specs: readonly LineageSpec[], repo: string): LineageItem[] {
  const isPlan = view === 'plano';
  const spec: LineageItem = { id, label: id, href: isPlan ? `/specs/${id}` : undefined, level: 'spec' };
  const plan: LineageItem[] = isPlan ? [{ id: `${id}-plano`, label: 'Plano' }] : [];
  return [repoItem(repo), ...projectLink(id, specs), spec, ...plan];
}

/** Trilha de linhagem da rota: do repositório até o item atual, que é o único sem link. */
export function lineageItems(route: Route, specs: readonly LineageSpec[], repo = ''): LineageItem[] {
  switch (route.page) {
    case 'dashboard':
      return [{ ...HOME, href: undefined }];
    case 'settings':
      return [{ id: 'settings', label: 'Configurações' }];
    case 'missing':
      return [HOME, { id: 'missing', label: 'Não encontrada' }];
    case 'conference':
      return [HOME, { id: 'conference', label: 'Conferir' }];
    case 'projects':
    case 'work':
      return [{ ...repoItem(repo), href: undefined }, { ...WORK, href: undefined }];
    case 'specs':
    case 'tasks':
    case 'documents':
      return [repoItem(repo), WORK, { id: route.page, label: LIST_LABELS[route.page] }];
    case 'project':
      return [repoItem(repo), { id: route.id, label: route.id, level: 'project' }];
    case 'spec':
      return specItems(route.id, route.view, specs, repo);
    case 'task':
      return [
        repoItem(repo),
        ...projectLink(route.spec, specs),
        { id: route.spec, label: route.spec, href: `/specs/${route.spec}`, level: 'spec' },
        { id: `${route.spec}/${route.task}`, label: route.task, level: 'task' },
      ];
  }
}
