import styles from './timeline.module.css';
import type { TimelineProps } from './timeline.types';

export function Timeline({ label, items, order = 'newest' }: TimelineProps) {
  const ordered = order === 'oldest' ? [...items].reverse() : items;

  return (
    <ol aria-label={label} className={styles.root}>
      {ordered.map((item, index) => (
        <li key={`${item.time}:${item.title}:${index}`} className={styles.item} data-last={index === ordered.length - 1 ? '' : undefined}>
          <span aria-hidden="true" data-part="dot" data-tone={item.tone ?? 'neutral'} className={styles.dot}>
            {item.icon}
          </span>
          <div className={styles.body}>
            <time className={styles.time}>{item.time}</time>
            <div data-part="title" className={styles.title}>{item.title}</div>
            {item.description ? <div className={styles.description}>{item.description}</div> : null}
            {item.adornment}
          </div>
        </li>
      ))}
    </ol>
  );
}
