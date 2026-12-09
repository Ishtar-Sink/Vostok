import { createRoot } from 'react-dom/client';
import '../../theme/tokens.css';
import '../../app.css';
import { Button } from '../button/button';
import { ConfirmDialog } from '../confirm-dialog/confirm-dialog';
import { Disclosure } from '../disclosure/disclosure';
import { Toast, ToastRegion } from '../toast/toast';
import { Callout } from './callout';

const params = new URLSearchParams(window.location.search);
document.documentElement.dataset.theme = params.get('tema') === 'escuro' ? 'dark' : 'light';
const dialogOpen = params.get('aberto') === 'dialogo';

const CALLOUT_TONES = ['neutral', 'accent', 'info', 'success', 'warning', 'danger'] as const;
const TOAST_TONES = ['info', 'success', 'warning', 'danger'] as const;

function Demo() {
  return (
    <main style={{ padding: 'var(--s6)', display: 'grid', gap: 'var(--s4)' }}>
      {CALLOUT_TONES.map((tone) => (
        <Callout key={tone} tone={tone} title={`Tom ${tone}`}>
          Aviso de exemplo
        </Callout>
      ))}
      <Disclosure title="Para o agente" defaultOpen>
        Texto de exemplo da seção.
      </Disclosure>
      <ToastRegion>
        {TOAST_TONES.map((tone) => (
          <Toast key={tone} tone={tone}>
            Retorno de exemplo
          </Toast>
        ))}
      </ToastRegion>
      <Button variant="secondary">Ação de fundo</Button>
      {dialogOpen ? (
        <ConfirmDialog
          open
          title="Descartar o rascunho?"
          description="O rascunho some e não volta."
          confirmLabel="Descartar"
          onConfirm={() => undefined}
          onCancel={() => undefined}
        />
      ) : null}
    </main>
  );
}

createRoot(document.getElementById('root') as HTMLElement).render(<Demo />);
