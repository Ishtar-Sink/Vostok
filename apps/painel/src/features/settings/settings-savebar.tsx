import { useRef, type ReactNode } from 'react';
import { Button } from '../../ui/button/button';
import { AlertTriangleIcon } from '../../ui/icons';
import type { BarState } from './settings-bar-state';
import styles from './settings-savebar.module.css';
import touch from './settings-touch.module.css';
import { useBarHeight } from './use-bar-height';

function filesText(files: string[]): string {
  const names = files.length > 1 ? `${files.slice(0, -1).join(', ')} e ${files[files.length - 1]}` : (files[0] ?? '');
  return `Salvo em vostok/config/${names}.`;
}

function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

function BarText({ state, onJump, onReload }: { state: BarState; onJump: () => void; onReload: () => void }) {
  const jump = <Button variant="ghost" size="md" className={styles.jump} onClick={onJump}>Ir ao campo</Button>;
  switch (state.kind) {
    case 'idle':
      return <>Nenhuma mudança.</>;
    case 'changes':
      return (
        <span>
          <strong>{plural(state.count, 'mudança', 'mudanças')}</strong> em {state.categories.join(', ')}
          {state.structural > 0 ? <span className={styles.structural}> · {state.structural} estrutural</span> : null}
        </span>
      );
    case 'invalid':
      return (
        <>
          <AlertTriangleIcon size={16} />
          <span>
            <strong>{`${plural(state.fields, 'campo', 'campos')} com erro.`}</strong> Corrija para salvar.
          </span>
          {jump}
        </>
      );
    case 'saving':
      return (
        <>
          <span className={styles.spinner} aria-hidden="true" />
          <span>{`Salvando ${plural(state.count, 'mudança', 'mudanças')}…`}</span>
        </>
      );
    case 'saved':
      return <>{filesText(state.files)}</>;
    case 'refused':
      return (
        <>
          <AlertTriangleIcon size={16} />
          <span>{state.text}</span>
          {state.canJump ? jump : null}
          {state.conflict ? <Button variant="ghost" size="md" className={styles.jump} onClick={onReload}>Recarregar</Button> : null}
        </>
      );
  }
}

/** A barra de salvar, presa ao pé da tela de borda a borda; os filhos são as caixas de confirmação, ancoradas nela. */
export function SettingsSaveBar({ state, onDiscard, onSave, onJump, onReload, children }: {
  state: BarState;
  onDiscard: () => void;
  onSave: () => void;
  onJump: () => void;
  onReload: () => void;
  children?: ReactNode;
}) {
  const barRef = useRef<HTMLDivElement>(null);
  useBarHeight(barRef);
  const alerting = state.kind === 'invalid' || state.kind === 'refused';
  return (
    <div ref={barRef} className={`${styles.bar} ${touch.touch}`} data-state={state.kind}>
      <div role={alerting ? 'alert' : 'status'} className={styles.text}>
        <BarText state={state} onJump={onJump} onReload={onReload} />
      </div>
      <Button variant="ghost" className={styles.discard} disabled={!state.discard} onClick={onDiscard}>Descartar</Button>
      <Button variant="primary" className={styles.save} disabled={!state.save} loading={state.kind === 'saving'} onClick={onSave}>
        {state.kind === 'saving' ? 'Salvando…' : 'Salvar'}
      </Button>
      {children}
    </div>
  );
}
