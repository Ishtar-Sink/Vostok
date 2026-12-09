import { useMemo } from 'react';
import styles from './prose.module.css';
import type { ProseProps } from './prose.types';
import { renderProseMarkdown } from './prose.utils';

export function Prose({ markdown, children, size = 'base', className, ...rest }: ProseProps) {
  const classes = [styles.root, styles[size], className].filter(Boolean).join(' ');
  const html = useMemo(() => (markdown === undefined ? '' : renderProseMarkdown(markdown)), [markdown]);
  if (markdown === undefined) {
    return (
      <div {...rest} className={classes}>
        {children}
      </div>
    );
  }
  // O HTML sai de renderProseMarkdown, que remove HTML cru e links perigosos.
  return <div {...rest} className={classes} dangerouslySetInnerHTML={{ __html: html }} />;
}
