import type { Route } from '../shared/router';
import { onLinkClick } from '../shared/router';
import { workHref } from '../shared/work-address';
import { Badge, HomeIcon, LayersIcon, SettingsIcon } from '../ui';
import type { NavItem, RenderNavLink } from '../ui/app-shell/nav.types';
import styles from './sidebar.module.css';

export const WORK_PAGES: ReadonlyArray<Route['page']> = ['projects', 'project', 'specs', 'spec', 'story', 'tasks', 'task', 'subtask', 'documents', 'work'];

/** Os menus da casca; o atual vem da página da rota e o contador, das pendências. Com `withSettings`, a barra inferior ganha Configurações como terceiro destino; na barra lateral, ele fica no rodapé. */
export function navItems(route: Route, pending = 0, withSettings = false): NavItem[] {
  const items: NavItem[] = [
    {
      id: 'home',
      label: 'Início',
      href: '/',
      icon: <HomeIcon />,
      current: route.page === 'dashboard',
      badge: pending > 0 ? pending : undefined,
    },
    { id: 'work', label: 'Trabalho', href: workHref(), icon: <LayersIcon />, current: WORK_PAGES.includes(route.page) },
  ];
  if (withSettings) items.push({ id: 'settings', label: 'Configurações', href: '/configuracoes', icon: <SettingsIcon />, current: route.page === 'settings' });
  return items;
}

/** Link do menu da barra lateral: ícone, rótulo e o contador. */
export const renderRichNavLink: RenderNavLink = (item, { className, 'aria-current': current }) => (
  <a href={item.href} className={[className, styles.navLink].join(' ')} aria-current={current} onClick={onLinkClick}>
    <span className={styles.navIcon} aria-hidden="true">
      {item.icon}
    </span>
    <span className={styles.navText}>
      <b>{item.label}</b>
    </span>
    {item.badge ? (
      <Badge tone="primary" className={styles.navCount}>
        {item.badge}
        <span className={styles.srOnly}> pendentes</span>
      </Badge>
    ) : null}
  </a>
);
