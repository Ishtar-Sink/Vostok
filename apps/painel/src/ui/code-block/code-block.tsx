import { useId } from 'react';
import type { CSSProperties } from 'react';
import { CopyButton } from '../copy-button/copy-button';
import styles from './code-block.module.css';
import type { CodeBlockProps } from './code-block.types';

export function CodeBlock({ code, language, caption, lineNumbers, highlightLines, wrap, maxLines, copyLabel = 'Copiar código' }: CodeBlockProps) {
  const captionId = useId();
  const scrollable = maxLines !== undefined;
  const style = scrollable ? ({ '--code-max-lines': maxLines } as CSSProperties) : undefined;
  const lines = code === '' ? [] : code.split('\n');

  return (
    <figure className={styles.root} data-language={language} data-wrap={wrap ? 'true' : 'false'}>
      {caption ? <figcaption id={captionId} className={styles.caption}>{caption}</figcaption> : null}
      <div className={styles.frame}>
        <pre
          className={styles.pre}
          style={style}
          role={scrollable ? 'region' : undefined}
          tabIndex={scrollable ? 0 : undefined}
          aria-labelledby={caption ? captionId : undefined}
          aria-label={scrollable && !caption ? 'Código' : undefined}
          data-scrollable={scrollable ? 'true' : undefined}
        >
          <code>
            {lines.map((line, index) => (
              <span key={index} className={styles.line} data-highlight={highlightLines?.includes(index + 1) ? '' : undefined}>
                {lineNumbers ? <span aria-hidden="true" className={styles.number}>{index + 1}</span> : null}
                {line}
                {'\n'}
              </span>
            ))}
          </code>
        </pre>
        <CopyButton text={code} label={copyLabel} className={styles.copy} />
      </div>
    </figure>
  );
}
