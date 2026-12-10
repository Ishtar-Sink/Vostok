import type { Route } from '../shared/router';
import { onLinkClick } from '../shared/router';
import { Badge, HomeIcon, LayersIcon } from '../ui';
import type { NavItem, RenderNavLink } from '../ui/app-shell/nav.types';
import styles from './sidebar.module.css';

export const WORK_PAGES: ReadonlyArray<Route['page']> = ['projects', 'project', 'specs', 'spec', 'tasks', 'task', 'documents'];

export const SUBTITLES: Record<string, string | undefined> = {
  work: 'A árvore do repositório',
};

/** Os dois menus da casca; o atual vem da página da rota e o contador, das pendências. */
export function navItems(route: Route, pending = 0): NavItem[] {
  return [
    {
      id: 'home',
      label: 'Início',
      href: '/',
      icon: <HomeIcon />,
      current: route.page === 'dashboard',
      badge: pending > 0 ? pending : undefined,
    },
    { id: 'work', label: 'Trabalho', href: '/projetos', icon: <LayersIcon />, current: WORK_PAGES.includes(route.page) },
  ];
}

/** Link do menu da barra lateral: ícone, rótulo com subtítulo e o contador. */
export const renderRichNavLink: RenderNavLink = (item, { className, 'aria-current': current }) => (
  <a href={item.href} className={[className, styles.navLink].join(' ')} aria-current={current} onClick={onLinkClick}>
    <span className={styles.navIcon} aria-hidden="true">
      {item.icon}
    </span>
    <span className={styles.navText}>
      <b>{item.label}</b>
      {SUBTITLES[item.id] ? <span>{SUBTITLES[item.id]}</span> : null}
    </span>
    {item.badge ? (
      <Badge tone="primary" className={styles.navCount}>
        {item.badge}
        <span className={styles.srOnly}> pendentes</span>
      </Badge>
    ) : null}
  </a>
);
