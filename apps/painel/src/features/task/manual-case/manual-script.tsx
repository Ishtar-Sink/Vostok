import { useState } from 'react';
import { Callout } from '../../../ui';
import { ExpectedBlocks, NumberedList, type ExpectedBlocksProps } from '../evidence-review/decision-panel';
import { ExpectedChecklist } from '../evidence-review/expected-checklist';
import { BEFORE_PREFIX, type Marks, type MarkValue } from '../evidence-review/review-marks';
import { ItemNote } from './item-note';
import styles from './manual-case.module.css';
import type { CaseAnswersState } from './use-case-answers';

const KEEP_BEFORE = 'O resultado de antes pode ser trocado, mas não apagado.';

export interface ManualScriptProps extends ExpectedBlocksProps {
  answers: CaseAnswersState;
  /** Os itens do Antes recebem marca. */
  beforeEditable: boolean;
  /** Por que não há resultado de antes; vazio quando há ou ainda pode haver. */
  missingBefore: string;
}

function Part({ title, items = [] }: { title: string; items?: readonly string[] }) {
  if (items.length === 0) return null;
  return (
    <section className={styles.part}>
      <h3>{title}</h3>
      <NumberedList items={items} />
    </section>
  );
}

/** O servidor guarda o resultado de antes quando a última marca dele some: apagar só na tela enganaria. */
function isLastResult(item: string, marks: Marks): boolean {
  const results = Object.keys(marks).filter((key) => key.startsWith(BEFORE_PREFIX) && marks[key] !== 'blocked');
  return results.length === 1 && results[0] === item;
}

function BeforePart({ entry, answers, beforeEditable, missingBefore }: ManualScriptProps) {
  const [kept, setKept] = useState(false);
  const items = entry.notes.before ?? [];
  if (items.length === 0) return null;

  function mark(item: string, value: MarkValue | null) {
    const refused = value === null && isLastResult(item, answers.marks);
    setKept(refused);
    if (!refused) answers.mark(item, value);
  }

  return (
    <section className={styles.part}>
      <h3>Antes</h3>
      <ExpectedChecklist
        items={items}
        label="Antes"
        prefix={BEFORE_PREFIX}
        marks={answers.marks}
        editable={beforeEditable && !missingBefore}
        onMark={mark}
        noteOf={(item) => <ItemNote item={item} answers={answers} />}
      />
      {missingBefore ? <p className={styles.note}>{`Sem resultado de antes: ${missingBefore}`}</p> : null}
      <div role="status">{kept ? <Callout tone="info">{KEEP_BEFORE}</Callout> : null}</div>
    </section>
  );
}

/** Roteiro do teste manual, na ordem em que se testa. */
export function ManualScript(props: ManualScriptProps) {
  const { entry, marks, editable, onMark, answers } = props;
  const { prepare, steps } = entry.notes;
  return (
    <>
      <Part title="Preparar" items={prepare} />
      <Part title="Passos" items={steps} />
      <BeforePart {...props} />
      <ExpectedBlocks entry={entry} marks={marks} editable={editable} onMark={onMark} manual noteOf={(item) => <ItemNote item={item} answers={answers} />} />
    </>
  );
}
