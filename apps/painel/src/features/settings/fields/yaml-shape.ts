/**
 * Leitura e escrita do texto YAML dos valores compostos das configurações, só nas formas que o
 * harness usa: mapas, listas de textos (em linha ou em blocos), listas de listas em linha e
 * escalares, com comentário de linha. O que não cabe aqui devolve `null`, e quem chama cai no texto.
 */
export type YamlScalar = { kind: 'escalar'; value: string | number | boolean; quote: '"' | "'" | null; trailing: string };
export type YamlList = { kind: 'lista'; items: string[]; flow: boolean; trailing: string };
export type YamlMap = { kind: 'mapa'; entries: Array<{ key: string; node: YamlNode }> };
export type YamlLists = { kind: 'listas'; items: YamlList[] };
export type YamlNode = YamlScalar | YamlList | YamlMap | YamlLists;

const KEY_LINE = /^([A-Za-z0-9_][\w.\-/]*):(?:[ \t]+(.*))?$/;
const NUMBER = /^-?(0|[1-9]\d*)(\.\d+)?$/;
const BAD_START = /^[#&*!|>%@{}\]?:]/;

type Parsed<T> = { node: T; next: number } | null;

function parseQuoted(text: string): { value: string; quote: '"' | "'"; rest: string } | null {
  if (text.startsWith('"')) {
    const match = /^"((?:[^"\\]|\\.)*)"/.exec(text);
    if (!match) return null;
    try {
      return { value: JSON.parse(match[0]) as string, quote: '"', rest: text.slice(match[0].length) };
    } catch {
      return null;
    }
  }
  const match = /^'((?:[^']|'')*)'/.exec(text);
  if (!match) return null;
  return { value: match[1]!.replace(/''/g, "'"), quote: "'", rest: text.slice(match[0].length) };
}

/** O que sobra depois de um valor: só espaços e, se houver, um comentário. */
function validTrailing(rest: string): boolean {
  return /^[ \t]*(#.*)?$/.test(rest);
}

function splitFlow(inner: string): string[] | null {
  const items: string[] = [];
  let i = 0;
  const text = inner.trim();
  if (text === '') return items;
  while (i <= text.length) {
    while (text[i] === ' ') i += 1;
    let value: string;
    if (text[i] === '"' || text[i] === "'") {
      const quoted = parseQuoted(text.slice(i));
      if (!quoted) return null;
      value = quoted.value;
      i += text.slice(i).length - quoted.rest.length;
      while (text[i] === ' ') i += 1;
      if (i < text.length && text[i] !== ',') return null;
    } else {
      let end = text.indexOf(',', i);
      if (end < 0) end = text.length;
      value = text.slice(i, end).trim();
      if (value === '' || /[[\]{}"']/.test(value) || value.includes(': ') || BAD_START.test(value)) return null;
      i = end;
    }
    items.push(value);
    if (i >= text.length) break;
    i += 1; // vírgula
    if (i >= text.length) return null;
  }
  return items;
}

function parseFlow(text: string): YamlList | null {
  const close = text.lastIndexOf(']');
  if (!text.startsWith('[') || close < 0) return null;
  // O fecha-colchete tem de ser o último fora de aspas: confere pelo resto.
  const rest = text.slice(close + 1);
  if (!validTrailing(rest)) return null;
  const items = splitFlow(text.slice(1, close));
  return items ? { kind: 'lista', items, flow: true, trailing: rest } : null;
}

function parseValue(raw: string): YamlScalar | YamlList | YamlMap | null {
  const text = raw.replace(/^[ \t]+/, '');
  if (text === '{}') return { kind: 'mapa', entries: [] };
  if (text.startsWith('[')) return parseFlow(text);
  if (text.startsWith('"') || text.startsWith("'")) {
    const quoted = parseQuoted(text);
    if (!quoted || !validTrailing(quoted.rest)) return null;
    return { kind: 'escalar', value: quoted.value, quote: quoted.quote, trailing: quoted.rest };
  }
  const comment = /[ \t]+#/.exec(text);
  const body = (comment ? text.slice(0, comment.index) : text).replace(/[ \t]+$/, '');
  const trailing = comment ? text.slice(comment.index) : '';
  if (body === '' || BAD_START.test(body) || body.includes(': ')) return null;
  if (body === 'true' || body === 'false') return { kind: 'escalar', value: body === 'true', quote: null, trailing };
  if (NUMBER.test(body)) {
    return String(Number(body)) === body ? { kind: 'escalar', value: Number(body), quote: null, trailing } : null;
  }
  if (/^-?\d/.test(body) && !Number.isNaN(Number(body))) return null;
  return { kind: 'escalar', value: body, quote: null, trailing };
}

function indentOf(line: string): number {
  return line.length - line.trimStart().length;
}

function parseBlock(lines: string[], start: number, indent: number): Parsed<YamlNode> {
  const first = lines[start]!;
  if (indentOf(first) !== indent || first.includes('\t')) return null;
  if (first.slice(indent).startsWith('- ')) return parseItems(lines, start, indent);
  return parseMap(lines, start, indent);
}

function parseItems(lines: string[], start: number, indent: number): Parsed<YamlList | YamlLists> {
  const values: Array<YamlScalar | YamlList> = [];
  let i = start;
  while (i < lines.length && indentOf(lines[i]!) === indent && lines[i]!.slice(indent).startsWith('- ')) {
    const value = parseValue(lines[i]!.slice(indent + 2));
    if (!value || value.kind === 'mapa') return null;
    values.push(value);
    i += 1;
  }
  if (i < lines.length && indentOf(lines[i]!) >= indent) return null;
  if (values.every((value): value is YamlList => value.kind === 'lista')) {
    return { node: { kind: 'listas', items: values }, next: i };
  }
  if (values.every((value): value is YamlScalar => value.kind === 'escalar' && value.trailing === '')) {
    return { node: { kind: 'lista', items: values.map((value) => String(value.value)), flow: false, trailing: '' }, next: i };
  }
  return null;
}

function parseMap(lines: string[], start: number, indent: number): Parsed<YamlMap> {
  const entries: YamlMap['entries'] = [];
  let i = start;
  while (i < lines.length && indentOf(lines[i]!) === indent) {
    const match = KEY_LINE.exec(lines[i]!.slice(indent));
    if (!match) return null;
    const key = match[1]!;
    if (entries.some((entry) => entry.key === key)) return null;
    const rest = match[2];
    if (rest !== undefined && rest.trim() !== '') {
      const value = parseValue(rest);
      if (!value) return null;
      entries.push({ key, node: value });
      i += 1;
      continue;
    }
    const child = i + 1;
    if (child >= lines.length || indentOf(lines[child]!) !== indent + 2) return null;
    const block = parseBlock(lines, child, indent + 2);
    if (!block) return null;
    entries.push({ key, node: block.node });
    i = block.next;
  }
  if (i < lines.length && indentOf(lines[i]!) > indent) return null;
  return { node: { kind: 'mapa', entries }, next: i };
}

export function parseYaml(text: string): YamlNode | null {
  const lines = text.replace(/\s+$/, '').split('\n');
  if (lines.length === 1 && lines[0] === '') return { kind: 'mapa', entries: [] };
  if (lines.some((line) => line.trim() === '' || line.trim().startsWith('#') || line.includes('\t'))) return null;
  const first = lines[0]!;
  if (indentOf(first) !== 0) return null;
  if (first.startsWith('- ') || KEY_LINE.test(first)) {
    const block = parseBlock(lines, 0, 0);
    return block && block.next === lines.length ? block.node : null;
  }
  if (lines.length !== 1) return null;
  const value = parseValue(first);
  return value && value.kind !== 'mapa' ? value : null;
}

const SPECIAL_START = /^[#&*!|>'"%@[\]{},\-?:]/;

function needsQuote(value: string, flow: boolean): boolean {
  return (
    value === '' ||
    value.includes(': ') ||
    value.includes(' #') ||
    value.endsWith(':') ||
    SPECIAL_START.test(value) ||
    /^(true|false)$/.test(value) ||
    (!Number.isNaN(Number(value)) && value.trim() !== '') ||
    (flow && /[,[\]]/.test(value))
  );
}

function text(value: string, flow = false): string {
  return needsQuote(value, flow) ? JSON.stringify(value) : value;
}

function scalarText(node: YamlScalar): string {
  if (typeof node.value === 'number') return String(node.value);
  if (typeof node.value === 'boolean') return node.value ? 'true' : 'false';
  if (node.quote === '"') return JSON.stringify(node.value);
  if (node.quote === "'") return `'${node.value.replace(/'/g, "''")}'`;
  return text(node.value);
}

function flowText(node: YamlList): string {
  return `[${node.items.map((item) => text(item, true)).join(', ')}]`;
}

function lines(node: YamlNode, indent: number): string[] {
  const pad = ' '.repeat(indent);
  switch (node.kind) {
    case 'escalar':
      return [pad + scalarText(node) + node.trailing];
    case 'lista':
      return node.flow ? [pad + flowText(node) + node.trailing] : node.items.map((item) => `${pad}- ${text(item)}`);
    case 'listas':
      return node.items.map((item) => `${pad}- ${flowText(item)}${item.trailing}`);
    case 'mapa':
      return node.entries.flatMap(({ key, node: child }) => {
        if (child.kind === 'escalar') return [`${pad}${key}: ${scalarText(child)}${child.trailing}`];
        if (child.kind === 'mapa' && child.entries.length === 0) return [`${pad}${key}: {}`];
        if (child.kind === 'lista' && (child.flow || child.items.length === 0)) {
          return [`${pad}${key}: ${flowText(child)}${child.trailing}`];
        }
        if (child.kind === 'listas' && child.items.length === 0) return [`${pad}${key}: []`];
        return [`${pad}${key}:`, ...lines(child, indent + 2)];
      });
  }
}

export function stringifyYaml(node: YamlNode): string {
  return lines(node, 0).join('\n');
}

/** Mesma forma do nó, com texto vazio, número 0, `false` e listas vazias. */
export function emptyLike(node: YamlNode): YamlNode {
  switch (node.kind) {
    case 'escalar': {
      const value = typeof node.value === 'number' ? 0 : typeof node.value === 'boolean' ? false : '';
      return { kind: 'escalar', value, quote: node.quote, trailing: '' };
    }
    case 'lista':
      return { ...node, items: [], trailing: '' };
    case 'listas':
      return { kind: 'listas', items: [] };
    case 'mapa':
      return { kind: 'mapa', entries: node.entries.map(({ key, node: child }) => ({ key, node: emptyLike(child) })) };
  }
}
