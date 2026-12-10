const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** Há quanto tempo o item espera, em texto curto; sem data válida, nada. */
export function waitingAge(iso: string, now: number): string | undefined {
  const then = Date.parse(iso);
  if (!iso || Number.isNaN(then)) return undefined;
  const elapsed = now - then;
  if (elapsed < MINUTE) return 'agora';
  if (elapsed < HOUR) return `há ${String(Math.floor(elapsed / MINUTE))} min`;
  if (elapsed < DAY) return `há ${String(Math.floor(elapsed / HOUR))} h`;
  if (elapsed < 2 * DAY) return 'ontem';
  return `há ${String(Math.floor(elapsed / DAY))} dias`;
}
