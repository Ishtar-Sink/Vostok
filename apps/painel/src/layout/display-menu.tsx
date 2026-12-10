import { SlidersHorizontal } from 'lucide-react';
import { useState } from 'react';
import type { Theme } from '../main';
import { onLinkClick } from '../shared/router';
import { IconButton, Popover, SegmentedField, SettingsIcon } from '../ui';
import { createIcon } from '../ui/icons/icon';
import styles from './layout.module.css';

const SlidersIcon = createIcon(SlidersHorizontal, 'SlidersIcon');

const THEME_OPTIONS = [
  { value: 'light', label: 'Claro' },
  { value: 'dark', label: 'Escuro' },
];

interface DisplayMenuProps {
  theme: Theme;
  onThemeChange: (theme: Theme) => void;
}

/** Botão de ajustes da topbar: o tema e o link das configurações. */
export function DisplayMenu({ theme, onThemeChange }: DisplayMenuProps) {
  const [open, setOpen] = useState(false);
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  return (
    <>
      <IconButton
        ref={setAnchor}
        aria-label="Exibição: tema"
        aria-haspopup="true"
        aria-expanded={open}
        icon={<SlidersIcon />}
        onClick={() => { setOpen((current) => !current); }}
      />
      <Popover open={open} onClose={() => { setOpen(false); }} label="Exibição" anchor={anchor} placement="bottom-end">
        <div className={styles.displayMenu}>
          <SegmentedField label="Tema" options={THEME_OPTIONS} value={theme} onChange={(value) => { onThemeChange(value as Theme); }} />
          <a
            href="/configuracoes"
            className={styles.displayLink}
            onClick={(event) => {
              setOpen(false);
              onLinkClick(event);
            }}
          >
            <SettingsIcon size={16} />
            Configurações
          </a>
        </div>
      </Popover>
    </>
  );
}
