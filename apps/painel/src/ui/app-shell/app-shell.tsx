import { useCallback, useId, useRef, useState } from 'react';
import { COMPACT_QUERY, DEFAULT_APP_SHELL_LABELS } from './app-shell.constants';
import styles from './app-shell.module.css';
import type { AppShellProps } from './app-shell.types';
import { BottomNav } from './bottom-nav';
import { Sidebar } from './sidebar';
import { Topbar } from './topbar';
import { useMediaQuery } from './use-media-query';

/** Três linhas do botão de menu; o `IconButton` entra no lugar na troca da TASK-14. */
function MenuGlyph() {
  return (
    <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
      <path d="M4 6h16M4 12h16M4 18h16" />
    </svg>
  );
}

/** Seta do botão da coluna lateral; aponta para o lado em que a coluna vai. */
function AsideGlyph({ rail }: { rail: boolean }) {
  return (
    <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={rail ? 'M15 6l-6 6 6 6' : 'M9 6l6 6-6 6'} />
    </svg>
  );
}

/**
 * Estrutura da aplicação: link de pular, `Sidebar`, `Topbar`, `<main>` e a coluna `aside` à direita.
 * Abaixo de 720 px, a navegação vira gaveta com botão de menu ou `BottomNav`, conforme `mobileNav`,
 * e a coluna `aside` não é desenhada.
 */
export function AppShell({
  sidebar,
  topbar,
  mobileNav = 'drawer',
  hideNavigation = false,
  children,
  aside,
  asideMode = 'full',
  onAsideModeChange,
  asideLabel,
  labels,
  className,
  ...rest
}: AppShellProps) {
  const text = { ...DEFAULT_APP_SHELL_LABELS, ...labels };
  const sidebarId = useId();
  const mainId = useId();
  const menuButton = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const compact = useMediaQuery(COMPACT_QUERY);
  const showNavigation = !hideNavigation;
  const drawerMode = showNavigation && compact && mobileNav === 'drawer';
  const bottomMode = showNavigation && compact && mobileNav === 'bottom';
  const drawerOpen = drawerMode && open;
  const showAside = aside !== undefined && asideMode !== 'hidden' && !compact;
  const rail = asideMode === 'rail';

  const close = useCallback(() => {
    setOpen(false);
    menuButton.current?.focus();
  }, []);

  // Ao sair do modo compacto, a gaveta fecha; o ajuste no render evita um efeito em cascata.
  const [wasCompact, setWasCompact] = useState(compact);
  if (compact !== wasCompact) {
    setWasCompact(compact);
    if (!compact) setOpen(false);
  }

  const menu = drawerMode ? (
    <button
      ref={menuButton}
      type="button"
      className={styles.menuButton}
      aria-label={text.openMenu}
      aria-expanded={drawerOpen}
      aria-controls={sidebarId}
      onClick={() => {
        setOpen(true);
      }}
    >
      <MenuGlyph />
    </button>
  ) : null;

  const classes = [styles.root, className].filter(Boolean).join(' ');
  return (
    <div {...rest} className={classes} data-mobile-nav={mobileNav} data-aside={asideMode}>
      {showNavigation ? (
        <a href={`#${mainId}`} className={styles.skipLink}>
          {text.skipToContent}
        </a>
      ) : null}
      {showNavigation && !bottomMode ? (
        <Sidebar
          {...sidebar}
          id={sidebarId}
          drawer={drawerMode}
          open={drawerOpen}
          onClose={close}
        />
      ) : null}
      {drawerOpen ? (
        // O fundo fecha a gaveta pelo mouse; pelo teclado, o Escape já fecha.
        <div className={styles.scrim} aria-hidden="true" onClick={close} />
      ) : null}
      <div className={styles.column}>
        {topbar || drawerMode ? (
          <Topbar
            {...topbar}
            start={
              <>
                {menu}
                {topbar?.start}
              </>
            }
          />
        ) : null}
        <div className={styles.body}>
          <main id={mainId} tabIndex={-1} className={styles.main}>
            {children}
          </main>
          {showAside ? (
            <aside aria-label={asideLabel} className={styles.aside}>
              {onAsideModeChange ? (
                <button
                  type="button"
                  className={styles.asideToggle}
                  aria-label={rail ? text.asideExpand : text.asideCollapse}
                  onClick={() => {
                    onAsideModeChange(rail ? 'full' : 'rail');
                  }}
                >
                  <AsideGlyph rail={rail} />
                </button>
              ) : null}
              {aside}
            </aside>
          ) : null}
        </div>
      </div>
      {bottomMode ? (
        <BottomNav items={sidebar.items} renderLink={sidebar.renderLink} labels={sidebar.labels} />
      ) : null}
    </div>
  );
}
