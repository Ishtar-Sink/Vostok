import { readFileSync, existsSync } from 'node:fs';

const MARK_START = '<!-- contraste:inicio -->';
const MARK_END = '<!-- contraste:fim -->';
const HEX = /^`(#[0-9a-fA-F]{6})`$/;
const NON_NUMERIC_MINIMUMS = ['decorativo', 'informativo'];

function channel(value) {
  const c = value / 255;
  return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
}

export function luminance(hex) {
  const n = parseInt(hex.replace('#', ''), 16);
  return (
    0.2126 * channel((n >> 16) & 255) +
    0.7152 * channel((n >> 8) & 255) +
    0.0722 * channel(n & 255)
  );
}

export function ratio(fg, bg) {
  const a = luminance(fg);
  const b = luminance(bg);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

function parsePair(line) {
  const cells = line.split('|').slice(1, -1).map((cell) => cell.trim());
  if (cells.length !== 5) return null;
  const [group, name, fg, bg, minimum] = cells;
  const fgMatch = HEX.exec(fg);
  const bgMatch = HEX.exec(bg);
  if (!fgMatch || !bgMatch) return null;
  return { group, name, fg: fgMatch[1], bg: bgMatch[1], minimum };
}

export function readPairs(text) {
  const start = text.indexOf(MARK_START);
  const end = text.indexOf(MARK_END);
  if (start < 0 || end < start) return [];
  return text
    .slice(start + MARK_START.length, end)
    .split('\n')
    .filter((line) => line.trim().startsWith('|'))
    .map(parsePair)
    .filter(Boolean);
}

export function evaluate(pair) {
  const value = ratio(pair.fg, pair.bg);
  if (NON_NUMERIC_MINIMUMS.includes(pair.minimum)) {
    return { value, status: pair.minimum };
  }
  const minimum = parseFloat(pair.minimum.replace(',', '.'));
  return { value, status: value >= minimum ? 'ok' : 'FALHA' };
}

function run(file) {
  if (!file || !existsSync(file)) {
    console.error('uso: node contraste.mjs <arquivo.md> (arquivo não encontrado)');
    return 2;
  }
  const pairs = readPairs(readFileSync(file, 'utf8'));
  if (pairs.length === 0) {
    console.error(`nenhum par entre ${MARK_START} e ${MARK_END} em ${file}`);
    return 2;
  }
  let below = 0;
  for (const pair of pairs) {
    const { value, status } = evaluate(pair);
    if (status === 'FALHA') below += 1;
    console.log(
      `${pair.group} | ${pair.name} | ${pair.fg} sobre ${pair.bg} | ${value.toFixed(2)}:1 | mín ${pair.minimum} | ${status}`,
    );
  }
  console.log(`pares=${pairs.length} abaixo=${below}`);
  return below > 0 ? 1 : 0;
}

process.exitCode = run(process.argv[2]);
