import { useEffect, useState, type ReactNode } from 'react';
import type { OpenSpec } from '../shared/api';
import { onLinkClick, type Route } from '../shared/router';
import type { Theme } from '../main';
import { COMPACT_QUERY } from '../ui/app-shell/app-shell.constants';
import { useMediaQuery } from '../ui/app-shell/use-media-query';
import type { RenderNavLink } from '../ui/app-shell/nav.types';
import type { ConnectionState } from '../ui/connection-status/connection-status.types';
import { AppShell, BottomSheet, ConnectionStatus, IconButton, KanbanIcon, SettingsIcon } from '../ui';
import { LineageTrail } from './lineage-trail';
import { lineageItems } from './lineage';
import { navItems, renderRichNavLink } from './nav-items';
import { Brand } from './brand';
import { ThemeButton } from './theme-button';
import { ActiveList } from './active-list';
import styles from './layout.module.css';

export interface PainelShellProps {
  name: string;
  icon: string;
  route: Route;
  specs: OpenSpec[];
  pending: number;
  theme: Theme;
  onThemeChange: (theme: Theme) => void;
  connected: boolean | null;
  children: ReactNode;
}

const CONNECTION_LABELS = { syncing: () => 'Conectando', offline: 'Reconectando' };

const renderLink: RenderNavLink = (item, { className, children, 'aria-current': current }) => (
  <a href={item.href} className={className} aria-current={current} onClick={onLinkClick}>
    {children}
  </a>
);

function currentSpec(route: Route): string | undefined {
  if (route.page === 'spec') return route.id;
  if (route.page === 'story') return route.spec;
  if (route.page === 'task' || route.page === 'subtask') return route.spec ?? undefined;
  return undefined;
}

function connectionState(connected: boolean | null): ConnectionState {
  if (connected === null) return 'syncing';
  return connected ? 'online' : 'offline';
}

function ConnectionIndicator({ connected }: { connected: boolean | null }) {
  if (connected !== true) return <ConnectionStatus state={connectionState(connected)} labels={CONNECTION_LABELS} />;
  return (
    <span className={styles.live} role="status">
      <span className={styles.liveDot} aria-hidden="true" />
      Ao vivo
    </span>
  );
}

function SettingsLink({ current }: { current: boolean }) {
  return (
    <a href="/configuracoes" className={styles.footerLink} aria-current={current ? 'page' : undefined} onClick={onLinkClick}>
      <SettingsIcon size={20} />
      Configurações
    </a>
  );
}

export function PainelShell({ name, icon, route, specs, pending, theme, onThemeChange, connected, children }: PainelShellProps) {
  const compact = useMediaQuery(COMPACT_QUERY);
  const [listOpen, setListOpen] = useState(false);
  const settingsCurrent = route.page === 'settings';
  const list = <ActiveList specs={specs} current={currentSpec(route)} heading={!compact} />;

  useEffect(() => {
    setListOpen(false);
  }, [route]);

  return (
    <>
      <AppShell
        mobileNav="bottom"
        sidebar={{
          brand: <Brand name={name} icon={icon} />,
          items: navItems(route, pending, compact),
          renderLink: compact ? renderLink : renderRichNavLink,
          footer: <SettingsLink current={settingsCurrent} />,
          children: list,
        }}
        topbar={{
          start: compact ? <IconButton aria-label="Abrir Em andamento" icon={<KanbanIcon />} onClick={() => { setListOpen(true); }} /> : null,
          center: <div className={styles.trail}><LineageTrail items={lineageItems(route, specs)} compact={compact} /></div>,
          end: (
            <div className={styles.topbarEnd}>
              <ConnectionIndicator connected={connected} />
              <ThemeButton theme={theme} onThemeChange={onThemeChange} />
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
          open={listOpen}
          onClose={() => { setListOpen(false); }}
          title="Em andamento"
          footer={<div className={styles.sheetFooter}><SettingsLink current={settingsCurrent} /></div>}
        >
          {list}
        </BottomSheet>
      ) : null}
    </>
  );
}
