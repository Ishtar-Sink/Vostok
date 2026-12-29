import { ExpectedBlocks, NumberedList, type ExpectedBlocksProps } from '../evidence-review/decision-panel';
import styles from './manual-case.module.css';

function Part({ title, items = [] }: { title: string; items?: readonly string[] }) {
  if (items.length === 0) return null;
  return (
    <section className={styles.part}>
      <h3>{title}</h3>
      <NumberedList items={items} />
    </section>
  );
}

/** Roteiro do teste manual, na ordem em que se testa. */
export function ManualScript(expected: ExpectedBlocksProps) {
  const { prepare, steps, before } = expected.entry.notes;
  return (
    <>
      <Part title="Preparar" items={prepare} />
      <Part title="Passos" items={steps} />
      <Part title="Antes" items={before} />
      <ExpectedBlocks {...expected} />
    </>
  );
}
