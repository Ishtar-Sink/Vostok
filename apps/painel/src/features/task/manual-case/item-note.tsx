import { useState } from 'react';
import { Button, TextAreaField } from '../../../ui';
import type { CaseAnswersState } from './use-case-answers';
import styles from './manual-case.module.css';

/** Um motivo costuma passar de uma linha na tela estreita. */
const MIN_ROWS = 2;
const MAX_ROWS = 6;

export interface ItemNoteProps {
  /** Código do item, como `2` ou `B1`. */
  item: string;
  answers: CaseAnswersState;
}

/** Nota de um item: fechada num botão até haver texto ou uma marca que pede explicação. */
export function ItemNote({ item, answers }: ItemNoteProps) {
  const [opened, setOpened] = useState(false);
  /** Enquanto se digita vale este texto: o servidor corta os espaços do que grava. */
  const [typed, setTyped] = useState<string | null>(null);
  const mark = answers.marks[item];
  const text = typed ?? answers.notes[item] ?? '';
  const asksNote = mark === 'fail' || mark === 'blocked';

  if (!opened && !asksNote && typed === null && text === '') {
    return (
      <Button variant="ghost" className={styles.annotate} aria-label={`Anotar o item ${item}`} onClick={() => setOpened(true)}>
        Anotar
      </Button>
    );
  }
  return (
    <div className={styles.itemNote}>
      <TextAreaField
        label={mark === 'blocked' ? `Motivo do bloqueio do item ${item}` : `Nota do item ${item}`}
        value={text}
        autoResize
        minRows={MIN_ROWS}
        maxRows={MAX_ROWS}
        className={styles.noteField}
        autoFocus={opened}
        onChange={(event) => {
          setTyped(event.target.value);
          answers.note(item, event.target.value);
        }}
        onBlur={() => {
          setTyped(null);
          void answers.flush();
        }}
      />
    </div>
  );
}
