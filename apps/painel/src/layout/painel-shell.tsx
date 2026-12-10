import { useEffect, useState, type ReactNode } from 'react';
import type { OpenSpec, ProjectSummary } from '../shared/api';
import { onLinkClick, type Route } from '../shared/router';
import type { Theme } from '../main';
import { COMPACT_QUERY } from '../ui/app-shell/app-shell.constants';
import { useMediaQuery } from '../ui/app-shell/use-media-query';
import type { RenderNavLink } from '../ui/app-shell/nav.types';
import type { ConnectionState } from '../ui/connection-status/connection-status.types';
import { AppShell, BottomSheet, ConnectionStatus, IconButton, KanbanIcon, MoonIcon, SettingsIcon, SunIcon } from '../ui';
import { LineageTrail } from './lineage-trail';
import { lineageItems } from './lineage';
import { activeSubtitle, navItems } from './nav-items';
import { ScopeTree } from './scope-tree';
import styles from './layout.module.css';

export interface PainelShellProps {
  name: string;
  icon: string;
  route: Route;
  specs: OpenSpec[];
  projects: ProjectSummary[];
  theme: Theme;
  onToggleTheme: () => void;
  connected: boolean | null;
  children: ReactNode;
}

const CONNECTION_LABELS = { syncing: () => 'Conectando', offline: 'Reconectando' };

const renderLink: RenderNavLink = (item, { className, children, 'aria-current': current }) => (
  <a href={item.href} className={className} aria-current={current} onClick={onLinkClick}>
    {children}
  </a>
);

function selectedNode(route: Route): string | undefined {
  if (route.page === 'project' || route.page === 'spec') return route.id;
  if (route.page === 'task') return `${route.spec}/${route.task}`;
  return undefined;
}

function connectionState(connected: boolean | null): ConnectionState {
  if (connected === null) return 'syncing';
  return connected ? 'online' : 'offline';
}

function SettingsLink({ current }: { current: boolean }) {
  return (
    <a href="/configuracoes" className={styles.footerLink} aria-current={current ? 'page' : undefined} onClick={onLinkClick}>
      <SettingsIcon size={20} />
      Configurações
    </a>
  );
}

function Brand({ name, icon }: { name: string; icon: string }) {
  return (
    <a href="/" onClick={onLinkClick} className={styles.brand}>
      {icon ? <img src={icon} alt="" className={styles.mark} /> : <i className={styles.mark} aria-hidden="true" />}
      <span className={styles.brandText}>
        <span className={styles.brandName}>{name}</span>
        <span className={styles.brandProduct}>Vostok</span>
      </span>
    </a>
  );
}

export function PainelShell({ name, icon, route, specs, projects, theme, onToggleTheme, connected, children }: PainelShellProps) {
  const compact = useMediaQuery(COMPACT_QUERY);
  const [treeOpen, setTreeOpen] = useState(false);
  const settingsCurrent = route.page === 'settings';
  const tree = <ScopeTree projects={projects} specs={specs} selected={selectedNode(route)} />;

  useEffect(() => {
    setTreeOpen(false);
  }, [route]);

  return (
    <>
      <AppShell
        mobileNav="bottom"
        sidebar={{
          brand: <Brand name={name} icon={icon} />,
          items: navItems(route),
          renderLink,
          footer: <SettingsLink current={settingsCurrent} />,
          children: (
            <>
              <p className={styles.subtitle}>{activeSubtitle(route)}</p>
              {tree}
            </>
          ),
        }}
        topbar={{
          start: compact ? <IconButton aria-label="Abrir a árvore" icon={<KanbanIcon />} onClick={() => { setTreeOpen(true); }} /> : null,
          center: <div className={styles.trail}><LineageTrail items={lineageItems(route, specs)} /></div>,
          end: (
            <div className={styles.topbarEnd}>
              <ConnectionStatus state={connectionState(connected)} labels={CONNECTION_LABELS} />
              <IconButton
                aria-label={theme === 'dark' ? 'Tema claro' : 'Tema escuro'}
                icon={theme === 'dark' ? <SunIcon /> : <MoonIcon />}
                onClick={onToggleTheme}
              />
            </div>
          ),
        }}
      >
        <div className={styles.page}>
          <div className={styles.pageInner}>{children}</div>
        </div>
      </AppShell>
      {compact ? (
        <BottomSheet
          open={treeOpen}
          onClose={() => { setTreeOpen(false); }}
          title="Escopo"
          footer={<div className={styles.sheetFooter}><SettingsLink current={settingsCurrent} /></div>}
        >
          {tree}
        </BottomSheet>
      ) : null}
    </>
  );
}
