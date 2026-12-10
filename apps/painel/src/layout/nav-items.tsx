import type { Route } from '../shared/router';
import { HomeIcon, LayersIcon } from '../ui/icons';
import type { NavItem } from '../ui/app-shell/nav.types';

export const WORK_PAGES: ReadonlyArray<Route['page']> = ['projects', 'project', 'specs', 'spec', 'tasks', 'task', 'documents'];

export const SUBTITLES = {
  home: 'O que só você pode fazer agora',
  work: 'A hierarquia de projetos, specs e tarefas',
} as const;

/** Os dois menus da casca; o atual vem da página da rota. */
export function navItems(route: Route): NavItem[] {
  return [
    { id: 'home', label: 'Para você', href: '/', icon: <HomeIcon />, current: route.page === 'dashboard' },
    { id: 'work', label: 'Trabalho', href: '/projetos', icon: <LayersIcon />, current: WORK_PAGES.includes(route.page) },
  ];
}

/** Subtítulo do menu atual; nas configurações e em endereço desconhecido não há menu atual. */
export function activeSubtitle(route: Route): string | undefined {
  if (route.page === 'dashboard') return SUBTITLES.home;
  return WORK_PAGES.includes(route.page) ? SUBTITLES.work : undefined;
}
