export type RuleBlock = {
  media: string | null;
  selectors: string[];
  declarations: Record<string, string>;
};

const squash = (text: string): string => text.trim().replace(/\s+/g, ' ');

function parseDeclarations(body: string): Record<string, string> {
  const declarations: Record<string, string> = {};
  for (const part of body.split(';')) {
    const colon = part.indexOf(':');
    if (colon < 0) continue;
    declarations[squash(part.slice(0, colon))] = squash(part.slice(colon + 1));
  }
  return declarations;
}

function closingBrace(css: string, open: number): number {
  let depth = 0;
  for (let i = open; i < css.length; i++) {
    if (css[i] === '{') depth++;
    if (css[i] === '}' && --depth === 0) return i;
  }
  throw new Error('chave sem fechamento no CSS; confira o arquivo');
}

function collect(css: string, media: string | null, blocks: RuleBlock[]): void {
  let cursor = 0;
  while (cursor < css.length) {
    const open = css.indexOf('{', cursor);
    if (open < 0) return;
    const header = squash(css.slice(cursor, open));
    const close = closingBrace(css, open);
    const body = css.slice(open + 1, close);
    if (header.startsWith('@media')) {
      collect(body, squash(header.slice('@media'.length)), blocks);
    } else {
      const selectors = header.split(',').map(squash);
      blocks.push({ media, selectors, declarations: parseDeclarations(body) });
    }
    cursor = close + 1;
  }
}

export function ruleBlocks(css: string): RuleBlock[] {
  const blocks: RuleBlock[] = [];
  collect(css.replace(/\/\*[\s\S]*?\*\//g, ''), null, blocks);
  return blocks;
}

export function blockOf(
  css: string,
  selector: string,
  media: string | null = null,
): Record<string, string> {
  return ruleBlocks(css)
    .filter((block) => block.media === media && block.selectors.includes(selector))
    .reduce((joined, block) => ({ ...joined, ...block.declarations }), {});
}

export function toPx(value: string, tokens: Record<string, string>): number {
  const px = /^(\d+(?:\.\d+)?)px$/.exec(value);
  if (px) return Number(px[1]);
  const calc = /^calc\(var\(--space\) \* (\d+)\)$/.exec(value);
  if (calc) return Number(calc[1]) * toPx(tokens['--space'], tokens);
  throw new Error('valor sem conversão em px: ' + value);
}
