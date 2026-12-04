import type { CatalogSetting, CatalogValue } from '../../shared/api';
import { Badge } from '../../ui/badge/badge';
import { CopyButton } from '../../ui/copy-button/copy-button';
import { NumberField } from '../../ui/number-field/number-field';
import { Switch } from '../../ui/switch/switch';
import { TagField } from '../../ui/tag-field/tag-field';
import styles from './settings-page.module.css';

function rowsOf(text: string): number {
  return Math.min(12, Math.max(3, text.split('\n').length));
}

function Control({ setting, value, error, onChange }: { setting: CatalogSetting; value: CatalogValue; error?: string; onChange: (valor: CatalogValue) => void }) {
  const inputId = `campo-${setting.chave}`;
  const invalid = error ? { 'aria-invalid': 'true' as const, 'aria-describedby': `erro-${setting.chave}` } : {};
  switch (setting.tipo) {
    case 'numero':
      return (
        <NumberField
          label={setting.rotulo}
          value={typeof value === 'number' ? value : null}
          error={error}
          onChange={(next) => onChange(next ?? '')}
        />
      );
    case 'booleano':
      return <Switch label={setting.rotulo} checked={value === true} onChange={onChange} />;
    case 'lista':
      return <TagField label={setting.rotulo} values={Array.isArray(value) ? value : []} onChange={onChange} />;
    case 'opcoes':
      return (
        <div className={styles.control}>
          <label htmlFor={inputId} className={styles.label}>{setting.rotulo}</label>
          <select id={inputId} className={styles.input} value={String(value)} onChange={(event) => onChange(event.currentTarget.value)} {...invalid}>
            {(setting.opcoes ?? []).map((option) => <option key={option} value={option}>{option}</option>)}
          </select>
        </div>
      );
    case 'bloco':
    case 'yaml': {
      const text = String(value);
      return (
        <div className={styles.control}>
          <label htmlFor={inputId} className={styles.label}>{setting.rotulo}</label>
          <textarea
            id={inputId}
            className={`${styles.input} ${styles.mono}`}
            rows={rowsOf(text)}
            value={text}
            spellCheck={false}
            onInput={(event) => onChange(event.currentTarget.value)}
            {...invalid}
          />
        </div>
      );
    }
    default:
      return (
        <div className={styles.control}>
          <label htmlFor={inputId} className={styles.label}>{setting.rotulo}</label>
          <input id={inputId} type="text" className={styles.input} value={String(value)} onInput={(event) => onChange(event.currentTarget.value)} {...invalid} />
        </div>
      );
  }
}

function Warning({ text }: { text: string }) {
  return (
    <p className={styles.warning}>
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d="M12 3 2 20h20L12 3Z" />
        <path d="M12 10v4M12 17.5v.01" />
      </svg>
      {text}
    </p>
  );
}

export function SettingField({ setting, value, error, highlighted, onChange }: {
  setting: CatalogSetting;
  value: CatalogValue;
  error?: string;
  highlighted?: boolean;
  onChange: (valor: CatalogValue) => void;
}) {
  return (
    <div id={setting.chave} className={styles.field} data-destaque={highlighted ? 'true' : undefined}>
      {setting.estrutural ? <Badge tone="warning">Estrutural</Badge> : null}
      <Control setting={setting} value={value} error={error} onChange={onChange} />
      {error && setting.tipo !== 'numero' ? <p id={`erro-${setting.chave}`} className={styles.error}>{error}</p> : null}
      {setting.ajuda ? <p className={styles.help}>{setting.ajuda}</p> : null}
      {setting.estrutural && setting.aviso ? <Warning text={setting.aviso} /> : null}
      <code className={styles.key}>{setting.chave}</code>
      {setting.skill ? (
        <p className={styles.ask}>
          Pelo chat: <code>{setting.skill.pedido}</code>
          <CopyButton text={setting.skill.pedido} label="Copiar o pedido" />
        </p>
      ) : null}
    </div>
  );
}
