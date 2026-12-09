import { Fragment } from 'react';
import { Kbd } from '../kbd/kbd';
import styles from './shortcut-legend.module.css';
import type { ShortcutLegendProps } from './shortcut-legend.types';

export function ShortcutLegend({ label, items, layout = 'inline' }: ShortcutLegendProps) {
  return (
    <ul aria-label={label} data-layout={layout} className={styles.root}>
      {items.map((item) => (
        <li key={`${item.keys.join('+')}:${item.description}`} className={styles.item}>
          <span className={styles.keys}>
            {item.keys.map((key, index) => (
              <Fragment key={`${index}:${key}`}>
                {index > 0 ? <span aria-hidden="true">+</span> : null}
                <Kbd>{key}</Kbd>
              </Fragment>
            ))}
          </span>
          <span>{item.description}</span>
        </li>
      ))}
    </ul>
  );
}
