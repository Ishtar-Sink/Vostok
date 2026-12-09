import { CodeBlock } from '../code-block/code-block';
import styles from './code-compare.module.css';
import type { CodeCompareProps, CodeCompareSide } from './code-compare.types';

function Side({ label, ...block }: CodeCompareSide) {
  return (
    <section aria-label={label} className={styles.side}>
      <div className={styles.label}>{label}</div>
      <CodeBlock {...block} />
    </section>
  );
}

export function CodeCompare({ before, after, layout = 'auto' }: CodeCompareProps) {
  return (
    <div role="group" data-layout={layout} className={styles.root}>
      {before ? <Side {...before} /> : null}
      <Side {...after} />
    </div>
  );
}
