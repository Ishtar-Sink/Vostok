import styles from './segmented-progress.module.css';
import type { ProgressSegment, SegmentedProgressProps } from './segmented-progress.types';

function describe(label: string, segments: readonly ProgressSegment[]): string {
  const parts = segments.map((segment) => `${segment.label}: ${String(segment.value)}`);
  return `${label}. ${parts.join(', ')}`;
}

/** Barra dividida por estado, com legenda; os segmentos viram botões com `onSegmentClick`. */
export function SegmentedProgress({
  label,
  segments,
  legend = 'below',
  onSegmentClick,
}: SegmentedProgressProps) {
  const drawn = segments.filter((segment) => segment.value > 0);
  const interactive = onSegmentClick !== undefined;
  const root = [styles.root, legend === 'inline' ? styles.inline : ''].filter(Boolean).join(' ');

  const bar = (
    <div className={styles.bar} role={interactive ? 'group' : 'img'} aria-label={describe(label, segments)}>
      {drawn.map((segment) =>
        interactive ? (
          <button
            key={segment.id}
            type="button"
            className={styles.segment}
            data-tone={segment.tone}
            style={{ flexGrow: segment.value }}
            aria-label={`${segment.label}: ${String(segment.value)}`}
            onClick={() => {
              onSegmentClick(segment.id);
            }}
          />
        ) : (
          <span
            key={segment.id}
            className={styles.segment}
            data-tone={segment.tone}
            style={{ flexGrow: segment.value }}
          />
        ),
      )}
    </div>
  );

  return (
    <div className={root} data-legend={legend}>
      {bar}
      {legend === 'none' ? null : (
        <ul className={styles.legend}>
          {segments.map((segment) => (
            <li key={segment.id} className={styles.legendItem}>
              <span className={styles.mark} data-tone={segment.tone} aria-hidden="true" />
              {segment.label} {segment.value}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
