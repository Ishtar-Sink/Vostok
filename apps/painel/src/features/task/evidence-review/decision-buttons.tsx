import { Button } from '../../../ui/button/button';
import { Kbd } from '../../../ui/kbd/kbd';
import type { DecisionAction } from './review-ask';
import styles from './evidence-review.module.css';

export interface DecisionButtonsProps {
  onAsk: (action: DecisionAction) => void;
  canReject: boolean;
  /** O teste manual também pode ser bloqueado. */
  canBlock: boolean;
  acceptOff: boolean;
  blockOff: boolean;
  /** ID do texto que explica o botão desligado. */
  hintId?: string;
  /** Manda a evidência para o fim da fila. */
  onSkip?: () => void;
  /** Mostra as dicas de tecla. */
  keys?: boolean;
}

function Key({ children }: { children: string }) {
  return (
    <Kbd aria-hidden="true" className={styles.key}>
      {children}
    </Kbd>
  );
}

/** Botões do rodapé na evidência que espera decisão. */
export function DecisionButtons({ onAsk, canReject, canBlock, acceptOff, blockOff, hintId, onSkip, keys }: DecisionButtonsProps) {
  return (
    <>
      {onSkip ? (
        <Button variant="ghost" title="Pular (S)" onClick={onSkip}>
          Pular
          {keys ? <Key>S</Key> : null}
        </Button>
      ) : null}
      {canBlock ? (
        <Button variant="secondary" disabled={blockOff} aria-describedby={blockOff ? hintId : undefined} onClick={() => onAsk('bloquear')}>
          Bloquear
        </Button>
      ) : null}
      {canReject ? (
        <Button variant="secondary" className={styles.reject} title={keys ? 'Recusar (R)' : undefined} onClick={() => onAsk('recusar')}>
          Recusar
          {keys ? <Key>R</Key> : null}
        </Button>
      ) : null}
      <Button variant="primary" title={keys ? 'Aceitar (A)' : undefined} disabled={acceptOff} aria-describedby={acceptOff ? hintId : undefined} onClick={() => onAsk('aceitar')}>
        Aceitar
        {keys ? <Key>A</Key> : null}
      </Button>
    </>
  );
}
