import { cleanup, render, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { Badge } from './badge';
import css from './badge.module.css?raw';

afterEach(cleanup);

const SOFT_TONES = ['primary', 'accent', 'success', 'warning', 'danger', 'info'];

describe('Badge', () => {
  it('usa o tom primary por padrão', () => {
    render(<Badge>Novo</Badge>);
    expect(screen.getByText('Novo').className).toMatch(/primary/);
  });

  it.each(SOFT_TONES)('o tom %s usa o fundo soft e a cor do tom', (tom) => {
    const regra = new RegExp(
      '\\.' + tom + '\\s*\\{[^}]*background:\\s*var\\(--' + tom + '-soft\\);[^}]*color:\\s*var\\(--' + tom + '\\)',
    );
    expect(css).toMatch(regra);
  });

  it('o tom neutral usa o fundo mudo e o texto mudo', () => {
    expect(css).toMatch(/\.neutral\s*\{[^}]*background:\s*var\(--surface-muted\);[^}]*color:\s*var\(--text-muted\)/);
  });

  it('números alinham em colunas', () => {
    expect(css).toMatch(/font-variant-numeric:\s*tabular-nums/);
  });

  it('o peso vem do token', () => {
    expect(css).toContain('font-weight: var(--font-weight-semibold, 600)');
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <Badge tone="warning">Pendente</Badge>
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
