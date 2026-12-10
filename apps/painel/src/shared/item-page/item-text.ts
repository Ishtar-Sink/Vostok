const BLOCK_START = /^(#|\||>|-|\*|```|\d+\.)/;

function withoutFrontMatter(lines: string[]): string[] {
  if (lines[0] !== '---') return lines;
  const end = lines.indexOf('---', 1);
  return end < 0 ? lines : lines.slice(end + 1);
}

function underHeading(lines: string[], heading: string): string[] {
  const start = lines.findIndex((line) => line.trim() === `## ${heading}`);
  if (start < 0) return lines;
  const rest = lines.slice(start + 1);
  const end = rest.findIndex((line) => line.startsWith('## '));
  return end < 0 ? rest : rest.slice(0, end);
}

/** Primeiro parágrafo do Markdown, sem formatação: a descrição curta do cabeçalho. */
export function leadOf(markdown: string, heading = ''): string {
  const body = withoutFrontMatter(markdown.split('\n'));
  const lines = heading ? underHeading(body, heading) : body;
  const start = lines.findIndex((line) => line.trim() !== '' && !BLOCK_START.test(line.trim()));
  if (start < 0) return '';
  const paragraph: string[] = [];
  for (const line of lines.slice(start)) {
    if (line.trim() === '' || BLOCK_START.test(line.trim())) break;
    paragraph.push(line.trim());
  }
  return paragraph.join(' ').replace(/\*\*|`/g, '');
}
