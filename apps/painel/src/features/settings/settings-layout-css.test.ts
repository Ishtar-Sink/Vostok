import { describe, expect, it } from 'vitest';
import categoryCss from './settings-category.module.css?raw';
import navCss from './settings-nav.module.css?raw';
import css from './settings-page.module.css?raw';
import rowCss from './setting-field.module.css?raw';

function block(source: string, selector: string): string {
  const escaped = selector.replace(/[.\[\]>*()'=-]/g, '\\$&');
  return new RegExp(`${escaped}\\s*\\{([^}]*)\\}`).exec(source)?.[1] ?? '';
}

function mediaBlock(source: string, query: string): string {
  const start = source.indexOf(`@media (${query})`);
  if (start < 0) return '';
  const open = source.indexOf('{', start);
  let depth = 1;
  let end = open + 1;
  while (depth > 0 && end < source.length) {
    if (source[end] === '{') depth += 1;
    if (source[end] === '}') depth -= 1;
    end += 1;
  }
  return source.slice(open + 1, end - 1);
}

describe('CSS da grade das configurações', () => {
  it('a lista fica fixa e depois do conteúdo na grade de duas colunas', () => {
    expect(block(css, '.layout')).toContain('grid-template-columns: minmax(0, 1fr) 232px');
    expect(block(css, '.layout > nav')).toContain('position: sticky');
  });

  it('a linha do campo tem duas colunas e empilha abaixo de 1100 px', () => {
    expect(block(rowCss, '.row')).toContain('grid-template-columns: minmax(0, 5fr) minmax(0, 6fr)');
    expect(mediaBlock(rowCss, 'max-width: 1099px')).toContain('grid-template-columns: minmax(0, 1fr)');
  });

  it('nada na grade encolhe por overflow oculto', () => {
    expect(block(css, '.layout > *')).toContain('min-width: 0');
    for (const source of [css, rowCss, navCss, categoryCss]) expect(source).not.toMatch(/overflow:\s*hidden/);
  });

  it('abaixo de 720 px a grade vira uma coluna e a lista deixa de ser fixa', () => {
    const small = mediaBlock(css, 'max-width: 719.98px');
    expect(small).toContain('grid-template-columns: minmax(0, 1fr)');
    expect(small).toContain('position: static');
  });

  it('a lista vence a cor do Button e corta o resumo sem overflow oculto', () => {
    expect(navCss).toMatch(/\.nav \.item\s*\{[^}]*color: var\(--text\)/);
    expect(block(navCss, '.summary')).toContain('overflow: clip');
  });
});
