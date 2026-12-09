const UNITS = ['B', 'KB', 'MB', 'GB'];
const STEP = 1024;

export function formatSize(bytes: number): string {
  let value = bytes;
  let index = 0;
  while (value >= STEP && index < UNITS.length - 1) {
    value /= STEP;
    index += 1;
  }
  return `${value.toLocaleString('pt-BR', { maximumFractionDigits: index === 0 ? 0 : 1 })} ${UNITS[index]}`;
}
