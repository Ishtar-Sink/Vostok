import type { CatalogSetting, CatalogValue } from '../../shared/api';
import { Badge } from '../../ui/badge/badge';
import { Callout } from '../../ui/callout/callout';
import { CopyButton } from '../../ui/copy-button/copy-button';
import { SettingInput } from './fields/setting-input';
import styles from './settings-page.module.css';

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
      {setting.estrutural && setting.aviso ? <Callout tone="warning">{setting.aviso}</Callout> : null}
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
