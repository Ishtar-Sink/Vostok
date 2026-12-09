import { cleanup, render, screen } from '@testing-library/react';
import axe from 'axe-core';
import { createRef } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { PageHeader } from './page-header';

afterEach(cleanup);

describe('PageHeader', () => {
  it('o título é o h1', () => {
    render(<PageHeader title="Specs" />);
    expect(screen.getByRole('heading', { level: 1, name: 'Specs' })).toBeTruthy();
  });

  it('mostra eyebrow, subtítulo, voltar e ações', () => {
    render(
      <PageHeader
        title="Specs"
        eyebrow="Trabalho"
        subtitle="Todas as specs"
        back={<a href="/">Voltar</a>}
        actions={<button type="button">Nova</button>}
      />,
    );
    expect(screen.getByText('Trabalho')).toBeTruthy();
    expect(screen.getByText('Todas as specs')).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Voltar' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Nova' })).toBeTruthy();
  });

  it('compacto esconde o subtítulo e marca data-compact', () => {
    const { container } = render(<PageHeader title="Specs" subtitle="Todas as specs" compact />);
    expect(screen.queryByText('Todas as specs')).toBeNull();
    expect(container.querySelector('header')?.hasAttribute('data-compact')).toBe(true);
  });

  it('preso marca data-stuck', () => {
    const { container } = render(<PageHeader title="Specs" stuck />);
    expect(container.querySelector('header')?.hasAttribute('data-stuck')).toBe(true);
  });

  it('className e atributos vão para o header', () => {
    const { container } = render(<PageHeader title="Specs" className="extra" data-x="1" />);
    const header = container.querySelector('header');
    expect(header?.className).toMatch(/extra/);
    expect(header?.getAttribute('data-x')).toBe('1');
  });

  it('headingRef aponta o h1', () => {
    const ref = createRef<HTMLHeadingElement>();
    render(<PageHeader title="Specs" headingRef={ref} />);
    expect(ref.current?.tagName).toBe('H1');
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <PageHeader title="Specs" subtitle="Todas" actions={<button type="button">Nova</button>} />
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
