import { cleanup, render, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { CodeCompare } from './code-compare';

afterEach(cleanup);

const before = { label: 'Antes', code: 'a = 1' };
const after = { label: 'Depois', code: 'a = 2' };

describe('CodeCompare', () => {
  it('mostra o rótulo e o código de after', () => {
    render(<CodeCompare after={after} />);
    expect(screen.getByText('Depois')).toBeTruthy();
    expect(screen.getByText('a = 2')).toBeTruthy();
  });

  it('mostra before quando informado e só after quando não', () => {
    const { rerender } = render(<CodeCompare before={before} after={after} />);
    expect(screen.getAllByRole('region')).toHaveLength(2);
    expect(screen.getByText('a = 1')).toBeTruthy();
    rerender(<CodeCompare after={after} />);
    expect(screen.getAllByRole('region')).toHaveLength(1);
    expect(screen.queryByText('a = 1')).toBeNull();
  });

  it('layout auto é o padrão e side e stacked mudam data-layout', () => {
    const { rerender } = render(<CodeCompare before={before} after={after} />);
    expect(screen.getByRole('group').getAttribute('data-layout')).toBe('auto');
    rerender(<CodeCompare before={before} after={after} layout="side" />);
    expect(screen.getByRole('group').getAttribute('data-layout')).toBe('side');
    rerender(<CodeCompare before={before} after={after} layout="stacked" />);
    expect(screen.getByRole('group').getAttribute('data-layout')).toBe('stacked');
  });

  it('os dois blocos usam o CodeBlock com o botão de copiar', () => {
    const { container } = render(<CodeCompare before={before} after={after} />);
    expect(container.querySelectorAll('figure pre code')).toHaveLength(2);
    expect(screen.getAllByRole('button', { name: 'Copiar código' })).toHaveLength(2);
  });

  it('cada bloco fica numa região com o nome do seu rótulo', () => {
    render(<CodeCompare before={before} after={after} />);
    const region = screen.getByRole('region', { name: 'Antes' });
    expect(within(region).getByText('a = 1')).toBeTruthy();
    expect(within(screen.getByRole('region', { name: 'Depois' })).getByText('a = 2')).toBeTruthy();
  });

  it('sem violação de axe', async () => {
    const { container } = render(<CodeCompare before={before} after={after} />);
    expect((await axe.run(container)).violations).toEqual([]);
  });
});
