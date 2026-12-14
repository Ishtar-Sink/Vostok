import type { Theme } from '../main';
import { IconButton, MoonIcon, SunIcon } from '../ui';

export interface ThemeButtonProps {
  theme: Theme;
  onThemeChange: (theme: Theme) => void;
}

export function ThemeButton({ theme, onThemeChange }: ThemeButtonProps) {
  const next: Theme = theme === 'dark' ? 'light' : 'dark';
  const label = next === 'dark' ? 'Usar o tema escuro' : 'Usar o tema claro';
  return (
    <IconButton
      aria-label={label}
      title={label}
      icon={theme === 'dark' ? <SunIcon /> : <MoonIcon />}
      onClick={() => {
        onThemeChange(next);
      }}
    />
  );
}
