import { useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import '../../theme/tokens.css';
import '../../app.css';
import { Tooltip } from '../tooltip/tooltip';
import { Popover } from './popover';

const params = new URLSearchParams(window.location.search);
document.documentElement.dataset.theme = params.get('tema') === 'escuro' ? 'dark' : 'light';

function Demo() {
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null);
  const copy = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    copy.current?.focus();
  }, []);

  return (
    <main style={{ padding: 'var(--s6)', display: 'grid', gap: 'var(--s6)', justifyItems: 'start' }}>
      <button type="button" ref={setAnchor}>
        RF-01
      </button>
      <Popover open anchor={anchor} label="Referência RF-01" onClose={() => undefined}>
        <strong style={{ fontFamily: 'var(--font-mono)' }}>RF-01</strong>
        <p>O painel roda em React.</p>
      </Popover>
      <div style={{ marginTop: '160px' }}>
        <Tooltip content="Copiar o ID">
          <button type="button" ref={copy}>
            Copiar
          </button>
        </Tooltip>
      </div>
    </main>
  );
}

createRoot(document.getElementById('root') as HTMLElement).render(<Demo />);
