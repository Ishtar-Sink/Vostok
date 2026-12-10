import styles from './progress-ring.module.css';

interface ProgressRingProps {
  done: number;
  total: number;
  size?: number;
  blocked?: boolean;
}

const LARGE_SIZE = 24;

function stateOf(done: number, total: number, blocked: boolean): 'done' | 'blocked' | 'progress' {
  if (total > 0 && done >= total) return 'done';
  return blocked ? 'blocked' : 'progress';
}

/** Anel de progresso das concluídas; sem total, mostra só o travessão. */
export function ProgressRing({ done, total, size = 14, blocked = false }: ProgressRingProps) {
  const text = `${String(done)} de ${String(total)} concluídas`;
  if (total === 0) {
    return (
      <span className={styles.root} title={text} data-state="progress">
        —
      </span>
    );
  }
  const stroke = size >= LARGE_SIZE ? 3.5 : 3;
  const radius = (size - stroke) / 2;
  const mid = size / 2;
  const circumference = 2 * Math.PI * radius;
  return (
    <span className={styles.root} title={text} data-state={stateOf(done, total, blocked)}>
      <svg width={size} height={size} viewBox={`0 0 ${String(size)} ${String(size)}`} aria-hidden="true" focusable="false">
        <circle className={styles.track} cx={mid} cy={mid} r={radius} fill="none" strokeWidth={stroke} />
        <circle
          className={styles.value}
          cx={mid}
          cy={mid}
          r={radius}
          fill="none"
          strokeWidth={stroke}
          strokeDasharray={circumference}
          strokeDashoffset={circumference * (1 - done / total)}
          strokeLinecap="round"
          transform={`rotate(-90 ${String(mid)} ${String(mid)})`}
        />
      </svg>
      <span className={styles.srOnly}>{text}</span>
    </span>
  );
}
