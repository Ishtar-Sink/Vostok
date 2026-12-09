import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { DataTable } from '../ui/data-table/data-table';
import tabelaCss from '../ui/data-table/data-table.module.css?raw';
import { blockOf, toPx } from './css-blocks';
import tokensCss from './tokens.css?raw';
import { fonts } from './tokens';

const base = blockOf(tokensCss, ':root');
const compacta = blockOf(tokensCss, "[data-density='compact']");

describe('tokens novos', () => {
  it('--font-mono e fonts.mono definem a mesma pilha mono', () => {
    expect(base['--font-mono']).toBe(
      "ui-monospace, 'Cascadia Code', 'SF Mono', Consolas, 'Liberation Mono', monospace",
    );
    expect(fonts.mono).toBe(base['--font-mono']);
  });

  it('compact reduz a linha e mantém o alvo mínimo de 24 px', () => {
    const minimo = toPx(base['--target-min'], base);
    expect(minimo).toBe(24);
    expect(toPx(base['--row-h'], base)).toBe(40);
    expect(toPx(compacta['--row-h'], base)).toBe(32);
    expect(toPx(compacta['--row-h'], base)).toBeGreaterThanOrEqual(minimo);
    expect(compacta['--row-fs']).toBe('var(--font-size-sm)');
    expect(compacta['--row-pad-y']).toBe('var(--s1)');
  });

  it('a tabela lê a altura e a fonte da linha dos tokens de densidade', () => {
    render(
      <div data-density="compact">
        <DataTable
          caption="Specs"
          columns={[{ id: 'id', header: 'ID', cell: (linha) => linha.id, primary: true }]}
          rows={[{ id: 'SPEC-001' }]}
          rowKey={(linha) => linha.id}
        />
      </div>,
    );
    expect(screen.getByRole('table', { name: 'Specs' }).closest('[data-density="compact"]')).not.toBeNull();
    expect(tabelaCss).toMatch(/\.table td\s*\{[^}]*height:\s*var\(--row-h\)/);
    expect(tabelaCss).toMatch(/\.table td\s*\{[^}]*padding:\s*var\(--row-pad-y\) 16px/);
    expect(tabelaCss).toMatch(/\.table\s*\{[^}]*font-size:\s*var\(--row-fs\)/);
  });
});
