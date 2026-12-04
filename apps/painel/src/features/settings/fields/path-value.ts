import type { PathSpec } from '../../../shared/api';

const parts = (path: string): string[] => path.split('/').filter((part) => part !== '' && part !== '.');

/**
 * Converte o caminho escolhido no navegador (a partir da raiz do projeto) para o valor da chave:
 * relativo à pasta do harness (`harness`) ou à raiz do projeto (`projeto`).
 */
export function toKeyPath(picked: string, base: PathSpec['base'], harness: string): string {
  const target = parts(picked);
  if (base === 'projeto') return target.length ? target.join('/') : '.';
  const root = parts(harness);
  let common = 0;
  while (common < root.length && common < target.length && root[common] === target[common]) common += 1;
  const up = Array<string>(root.length - common).fill('..');
  const result = [...up, ...target.slice(common)];
  return result.length ? result.join('/') : '.';
}
