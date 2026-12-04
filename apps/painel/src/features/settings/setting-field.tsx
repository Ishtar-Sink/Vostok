import type { CatalogSetting, CatalogValue } from '../../shared/api';
import { Badge } from '../../ui/badge/badge';
import { CopyButton } from '../../ui/copy-button/copy-button';
import { SettingInput } from './fields/setting-input';
import styles from './settings-page.module.css';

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
      <SettingInput setting={setting} value={value} error={error} onChange={onChange} />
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
