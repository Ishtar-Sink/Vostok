import { describe, expect, it } from 'vitest';
import { renderProseMarkdown } from './prose.utils';

describe('renderProseMarkdown', () => {
  it('link externo ganha rel noopener noreferrer', () => {
    expect(renderProseMarkdown('[a](https://exemplo.com)')).toContain('rel="noopener noreferrer"');
  });

  it('link interno fica sem rel', () => {
    const html = renderProseMarkdown('[a](/interno)');
    expect(html).toContain('href="/interno"');
    expect(html).not.toContain('rel=');
  });

  it('link javascript vira só texto', () => {
    const html = renderProseMarkdown('[clique](javascript:alert(1))');
    expect(html).not.toContain('<a');
    expect(html).toContain('clique');
  });

  it('esquema com espaço e maiúsculas também é bloqueado', () => {
    expect(renderProseMarkdown('[x]( JavaScript:alert(1))')).not.toContain('<a');
  });

  it('esquema escrito com entidade é bloqueado', () => {
    expect(renderProseMarkdown('[x](javascript&#58;alert(1))')).not.toContain('<a');
  });

  it('imagem https ganha loading lazy', () => {
    const html = renderProseMarkdown('![g](https://exemplo.com/a.png)');
    expect(html).toContain('loading="lazy"');
    expect(html).toContain('alt="g"');
  });

  it('imagem data vira o texto alternativo', () => {
    const html = renderProseMarkdown('![g](data:image/png;base64,AAAA)');
    expect(html).not.toContain('<img');
    expect(html).toContain('g');
  });

  it('html cru some', () => {
    const html = renderProseMarkdown('<script>alert(1)</script>\n\n<img src=x onerror="alert(1)">');
    expect(html).not.toContain('<script');
    expect(html).not.toContain('onerror');
    expect(html).not.toContain('alert(1)</script>');
  });

  it('tabela vem num contêiner de rolagem', () => {
    const html = renderProseMarkdown('| A |\n|---|\n| 1 |');
    expect(html.startsWith('<div class="')).toBe(true);
    expect(html).toContain('<table>');
  });
});
