import { cleanup, render, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { LoadingState, Skeleton } from './loading-state';

afterEach(cleanup);

const ROWS = '[aria-hidden="true"] > *';

describe('LoadingState', () => {
  it('é um status ocupado com o rótulo padrão', () => {
    render(<LoadingState />);
    const status = screen.getByRole('status');
    expect(status.getAttribute('aria-busy')).toBe('true');
    expect(status.textContent).toContain('Carregando');
  });

  it('label muda o texto lido', () => {
    render(<LoadingState label="Carregando as specs" />);
    expect(screen.getByRole('status').textContent).toContain('Carregando as specs');
  });

  it('rows define as linhas do esqueleto', () => {
    const { container, unmount } = render(<LoadingState rows={5} />);
    expect(container.querySelectorAll(ROWS).length).toBe(5);
    unmount();
    const padrao = render(<LoadingState />);
    expect(padrao.container.querySelectorAll(ROWS).length).toBe(3);
  });

  it('Skeleton repassa className e atributos', () => {
    const { container } = render(<Skeleton rows={2} className="extra" data-x="1" />);
    const root = container.firstElementChild as HTMLElement;
    expect(root.className).toMatch(/extra/);
    expect(root.getAttribute('data-x')).toBe('1');
  });

  it('className e atributos vão para o status', () => {
    render(<LoadingState className="extra" data-x="1" />);
    const status = screen.getByRole('status');
    expect(status.className).toMatch(/extra/);
    expect(status.getAttribute('data-x')).toBe('1');
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <LoadingState label="Carregando" rows={2} />
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
