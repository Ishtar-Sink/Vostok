import type { ReactNode } from 'react';
import type { CatalogSetting, CatalogValue } from '../../shared/api';
import { Badge } from '../../ui/badge/badge';
import { Button } from '../../ui/button/button';
import { Callout } from '../../ui/callout/callout';
import { CopyButton } from '../../ui/copy-button/copy-button';
import { SettingInput } from './fields/setting-input';
import { Marked } from './search-mark';
import styles from './setting-field.module.css';
import touch from './settings-touch.module.css';

/** Uma configuração em duas colunas: nome, descrição e chave à esquerda, o controle do tipo dela à direita. */
export function SettingField({ setting, value, error, changed, highlighted, note, terms = [], onChange, onUndo }: {
  setting: CatalogSetting;
  value: CatalogValue;
  error?: string;
  changed?: boolean;
  highlighted?: boolean;
  note?: ReactNode;
  terms?: string[];
  onChange: (valor: CatalogValue) => void;
  onUndo: (chave: string) => void;
}) {
  return (
    <div id={setting.chave} className={`${styles.row} ${touch.touch}`} data-changed={changed ? 'true' : undefined} data-destaque={highlighted ? 'true' : undefined}>
      <div data-column="label" className={styles.labelColumn}>
        <p className={styles.name}>
          <Marked text={setting.rotulo} terms={terms} />
          {setting.estrutural ? <Badge tone="warning" title={setting.aviso} className={styles.structuralBadge}>Estrutural</Badge> : null}
        </p>
        {setting.ajuda ? <p className={styles.help}><Marked text={setting.ajuda} terms={terms} /></p> : null}
        <code className={styles.key}><Marked text={setting.chave} terms={terms} /></code>
      </div>
      <div data-column="control" className={styles.controlColumn}>
        <SettingInput setting={setting} value={value} error={error} hideLabel onChange={onChange} />
        {setting.estrutural && changed && setting.aviso ? <Callout tone="warning">{setting.aviso}</Callout> : null}
        {setting.skill ? (
          <p className={styles.ask}>
            Também pelo chat: <code>{setting.skill.pedido}</code>
            <CopyButton text={setting.skill.pedido} label="Copiar o pedido" />
          </p>
        ) : null}
        {changed ? (
          <p className={styles.changed}>
            Alterado · <Button variant="ghost" size="md" onClick={() => onUndo(setting.chave)}>Desfazer</Button>
          </p>
        ) : null}
        {note ? <p className={styles.note}>{note}</p> : null}
      </div>
    </div>
  );
}
