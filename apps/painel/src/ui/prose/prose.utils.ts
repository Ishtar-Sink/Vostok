import { marked, type Tokens } from 'marked';
import { BASE_LOCAL, EXTERNAL_LINK, HREF_PROTOCOLS, SRC_PROTOCOLS } from './prose.constants';
import styles from './prose.module.css';

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function allowedUrl(raw: string, protocols: readonly string[]): string | null {
  const decoder = document.createElement('textarea');
  decoder.innerHTML = raw;
  const target = decoder.value.trim();
  try {
    return protocols.includes(new URL(target, BASE_LOCAL).protocol) ? target : null;
  } catch {
    return null;
  }
}

function titleAttribute(title: string | null | undefined): string {
  return title ? ` title="${escapeHtml(title)}"` : '';
}

export function renderProseMarkdown(markdown: string): string {
  const renderer = new marked.Renderer();
  const originalText = renderer.text.bind(renderer);
  const originalTable = renderer.table.bind(renderer);
  renderer.html = () => '';
  renderer.text = (token: Tokens.Text | Tokens.Escape) => originalText({ ...token, escaped: false } as Tokens.Text);
  renderer.table = (token: Tokens.Table) => `<div class="${styles.tableWrap}">${originalTable(token)}</div>`;
  renderer.link = function (this: typeof renderer, { href, title, tokens }: Tokens.Link) {
    const target = allowedUrl(href, HREF_PROTOCOLS);
    const label = this.parser.parseInline(tokens);
    if (target === null) return label;
    const rel = EXTERNAL_LINK.test(target) ? ' rel="noopener noreferrer"' : '';
    return `<a href="${escapeHtml(target)}"${titleAttribute(title)}${rel}>${label}</a>`;
  };
  renderer.image = ({ href, title, text }: Tokens.Image) => {
    const target = allowedUrl(href, SRC_PROTOCOLS);
    if (target === null) return escapeHtml(text);
    return `<img src="${escapeHtml(target)}" alt="${escapeHtml(text)}"${titleAttribute(title)} loading="lazy">`;
  };
  return marked.parse(markdown, { async: false, gfm: true, renderer });
}
