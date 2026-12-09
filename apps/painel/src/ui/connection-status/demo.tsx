import { createRoot } from 'react-dom/client';
import '../../theme/tokens.css';
import '../../app.css';
import { ConnectionStatus } from './connection-status';

const params = new URLSearchParams(window.location.search);
document.documentElement.dataset.theme = params.get('tema') === 'escuro' ? 'dark' : 'light';

function Demo() {
  return (
    <main style={{ padding: 'var(--s6)', display: 'grid', gap: 'var(--s4)', justifyItems: 'start' }}>
      <ConnectionStatus state="offline" />
      <ConnectionStatus state="syncing" progress={{ done: 2, total: 5 }} />
      <ConnectionStatus
        state="error"
        action={{ label: 'Tentar de novo', onAction: () => undefined }}
      />
      <ConnectionStatus state="synced" lastSyncedAt={Date.now() - 120000} />
    </main>
  );
}

createRoot(document.getElementById('root') as HTMLElement).render(<Demo />);
