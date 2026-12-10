import type { BreadcrumbItem } from '../ui/breadcrumbs/breadcrumbs.types';
import type { Route } from '../shared/router';

export interface LineageSpec {
  meta: { id: string; parent?: string };
}

const WORK: BreadcrumbItem = { id: 'work', label: 'Trabalho', href: '/projetos' };
const HOME: BreadcrumbItem = { id: 'home', label: 'Para você', href: '/' };

const LIST_LABELS = { specs: 'Specs', tasks: 'Tarefas', documents: 'Documentos' } as const;

function parentOf(specId: string, specs: readonly LineageSpec[]): string | undefined {
  return specs.find((spec) => spec.meta.id === specId)?.meta.parent;
}

function projectLink(specId: string, specs: readonly LineageSpec[]): BreadcrumbItem[] {
  const parent = parentOf(specId, specs);
  return parent ? [{ id: parent, label: parent, href: `/projetos/${parent}` }] : [];
}

function specItems(id: string, view: 'documento' | 'plano', specs: readonly LineageSpec[]): BreadcrumbItem[] {
  const isPlan = view === 'plano';
  const spec: BreadcrumbItem = { id, label: id, href: isPlan ? `/specs/${id}` : undefined };
  const plan: BreadcrumbItem[] = isPlan ? [{ id: `${id}-plano`, label: 'Plano' }] : [];
  return [WORK, ...projectLink(id, specs), spec, ...plan];
}

/** Trilha de linhagem da rota: do menu até o item atual, que é o único sem link. */
export function lineageItems(route: Route, specs: readonly LineageSpec[]): BreadcrumbItem[] {
  switch (route.page) {
    case 'dashboard':
      return [{ ...HOME, href: undefined }];
    case 'settings':
      return [{ id: 'settings', label: 'Configurações' }];
    case 'missing':
      return [HOME, { id: 'missing', label: 'Não encontrada' }];
    case 'projects':
      return [{ ...WORK, href: undefined }];
    case 'specs':
    case 'tasks':
    case 'documents':
      return [WORK, { id: route.page, label: LIST_LABELS[route.page] }];
    case 'project':
      return [WORK, { id: route.id, label: route.id }];
    case 'spec':
      return specItems(route.id, route.view, specs);
    case 'task':
      return [
        WORK,
        ...projectLink(route.spec, specs),
        { id: route.spec, label: route.spec, href: `/specs/${route.spec}` },
        { id: `${route.spec}/${route.task}`, label: route.task },
      ];
  }
}
