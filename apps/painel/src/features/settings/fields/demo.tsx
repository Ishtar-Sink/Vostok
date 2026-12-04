import { createRoot } from 'react-dom/client';
import { useState } from 'react';
import '../../../theme/tokens.css';
import '../../../app.css';
import { ALL_SETTINGS_URL, useResource, type AllSettings, type CatalogSetting, type CatalogValue } from '../../../shared/api';
import { Card } from '../../../ui/card/card';
import { SettingInput } from './setting-input';

const params = new URLSearchParams(window.location.search);
document.documentElement.dataset.theme = params.get('tema') === 'escuro' ? 'dark' : 'light';

const DEMO_KEYS = [
  'autonomy.max_decisions',
  'main.review.task',
  'autonomy.evidence_review',
  'tasks.regression_alert',
  'specs.front_matter',
  'main.paths.docs',
  'documents.brand.icon',
  'documents.brand.primary',
  'documents.light',
  'tasks.profile_weights',
  'tasks.profile_judgment',
  'reviews.diff_reviewers',
  'reviews.load_personas',
];

function Sample({ setting }: { setting: CatalogSetting }) {
  const [value, setValue] = useState<CatalogValue>(setting.valor);
  return (
    <Card as="section" id={setting.chave} style={{ display: 'grid', gap: 'var(--s3)', padding: 'var(--s4)', minWidth: 0 }}>
      <p style={{ margin: 0, display: 'flex', flexWrap: 'wrap', gap: 'var(--s2)', alignItems: 'baseline', fontSize: 'var(--font-size-sm)', color: 'var(--text-muted)' }}>
        <code style={{ overflowWrap: 'anywhere' }}>{setting.chave}</code>
        <span>{setting.tipo}</span>
      </p>
      <SettingInput setting={setting} value={value} onChange={setValue} />
      <output style={{ display: 'grid', gap: 'var(--s1)', minWidth: 0, fontSize: 'var(--font-size-sm)', color: 'var(--text-muted)' }}>
        Valor a gravar:
        <pre style={{ margin: 0, color: 'var(--text)', whiteSpace: 'pre-wrap', overflowWrap: 'anywhere', fontSize: 'var(--font-size-xs)' }}>
          {typeof value === 'string' ? value : JSON.stringify(value)}
        </pre>
      </output>
    </Card>
  );
}

function Demo() {
  const resource = useResource<AllSettings>(ALL_SETTINGS_URL, 0);
  const body =
    resource.kind === 'loading' ? (
      <p>Carregando as configurações</p>
    ) : resource.kind === 'error' ? (
      <p role="alert">{resource.message}</p>
    ) : (
      DEMO_KEYS.map((key) => {
        const setting = resource.data.chaves.find((item) => item.chave === key);
        return setting ? <Sample key={key} setting={setting} /> : <p key={key}>Chave ausente: {key}</p>;
      })
    );
  return (
    <main style={{ boxSizing: 'border-box', maxWidth: '760px', margin: '0 auto', padding: 'var(--s6) var(--s4)', display: 'grid', gap: 'var(--s5)' }}>
      <h1 style={{ margin: 0, fontFamily: 'var(--font-display)', fontSize: 'var(--font-size-xl)' }}>Campos das configurações</h1>
      {body}
    </main>
  );
}

createRoot(document.getElementById('root') as HTMLElement).render(<Demo />);
