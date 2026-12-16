import { useEffect, useRef } from 'react';
import { IconButton } from '../../ui/icon-button/icon-button';
import { CloseIcon, SearchIcon } from '../../ui/icons';
import { Kbd } from '../../ui/kbd/kbd';
import { TextField } from '../../ui/text-field/text-field';
import styles from './settings-search-field.module.css';

const NON_TEXT_INPUTS = ['button', 'checkbox', 'radio', 'submit', 'reset', 'file', 'range', 'color', 'image'];

function isTextEntry(target: EventTarget | null): boolean {
  if (target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true;
  if (target instanceof HTMLInputElement) return !NON_TEXT_INPUTS.includes(target.type);
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || target.closest('[role="textbox"], [role="combobox"], [role="listbox"]') !== null;
}

/** A busca do alto da tela; a tecla / fora de um campo de texto leva o foco até ela. */
export function SettingsSearchField({ value, onChange, compact }: { value: string; onChange: (text: string) => void; compact: boolean }) {
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const focusOnSlash = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.key !== '/') return;
      if (event.ctrlKey || event.altKey || event.metaKey || isTextEntry(event.target)) return;
      event.preventDefault();
      inputRef.current?.focus();
    };
    document.addEventListener('keydown', focusOnSlash);
    return () => document.removeEventListener('keydown', focusOnSlash);
  }, []);

  return (
    <div role="search" className={styles.search}>
      <SearchIcon size={20} className={styles.icon} />
      <TextField
        label="Buscar configuração"
        hideLabel
        type="search"
        autoComplete="off"
        className={styles.searchInput}
        placeholder={compact ? 'Buscar: nome, chave ou descrição' : 'Buscar configuração: nome, chave ou descrição'}
        value={value}
        ref={inputRef}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Escape') onChange('');
        }}
      />
      {value !== '' ? (
        <IconButton
          aria-label="Apagar o texto da busca"
          icon={<CloseIcon size={16} />}
          className={styles.clear}
          onClick={() => {
            onChange('');
            inputRef.current?.focus();
          }}
        />
      ) : compact ? null : (
        <Kbd className={styles.hint} aria-hidden="true">/</Kbd>
      )}
    </div>
  );
}
