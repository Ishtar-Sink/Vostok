import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { CodeBlock } from './code-block';

afterEach(cleanup);

const code = 'linha um\nlinha dois\nlinha três';

describe('CodeBlock', () => {
  it('renderiza o código dentro de pre e code', () => {
    const { container } = render(<CodeBlock code={code} />);
    const pre = container.querySelector('pre');
    expect(pre?.querySelector('code')?.textContent).toContain('linha dois');
  });

  it('language vira data-language', () => {
    const { container } = render(<CodeBlock code={code} language="bash" />);
    expect(container.querySelector('figure')?.getAttribute('data-language')).toBe('bash');
  });

  it('caption aparece como legenda ligada ao bloco', () => {
    const { container } = render(<CodeBlock code={code} caption="Exemplo" />);
    const caption = screen.getByText('Exemplo');
    expect(caption.tagName).toBe('FIGCAPTION');
    expect(container.querySelector('pre')?.getAttribute('aria-labelledby')).toBe(caption.id);
  });

  it('lineNumbers mostra um número por linha', () => {
    const { container } = render(<CodeBlock code={code} lineNumbers />);
    const numbers = Array.from(container.querySelectorAll('code [aria-hidden="true"]')).map((n) => n.textContent);
    expect(numbers).toEqual(['1', '2', '3']);
  });

  it('highlightLines marca só as linhas informadas com data-highlight', () => {
    const { container } = render(<CodeBlock code={code} highlightLines={[2]} />);
    const lines = Array.from(container.querySelectorAll('code > span'));
    expect(lines.map((line) => line.hasAttribute('data-highlight'))).toEqual([false, true, false]);
  });

  it('wrap muda data-wrap', () => {
    const { container, rerender } = render(<CodeBlock code={code} />);
    expect(container.querySelector('figure')?.getAttribute('data-wrap')).toBe('false');
    rerender(<CodeBlock code={code} wrap />);
    expect(container.querySelector('figure')?.getAttribute('data-wrap')).toBe('true');
  });

  it('maxLines limita a altura e a região rolável é focável por teclado', () => {
    const { container } = render(<CodeBlock code={code} maxLines={2} caption="Rolável" />);
    const pre = container.querySelector('pre') as HTMLElement;
    expect(pre.getAttribute('tabindex')).toBe('0');
    expect(pre.getAttribute('role')).toBe('region');
    expect(pre.style.getPropertyValue('--code-max-lines')).toBe('2');
    cleanup();
    const free = render(<CodeBlock code={code} />);
    expect(free.container.querySelector('pre')?.hasAttribute('tabindex')).toBe(false);
  });

  it('o botão de copiar entrega o código inteiro ao clipboard', () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    render(<CodeBlock code={code} lineNumbers />);
    fireEvent.click(screen.getByRole('button', { name: 'Copiar código' }));
    expect(writeText).toHaveBeenCalledWith(code);
  });

  it('copyLabel nomeia o botão', () => {
    render(<CodeBlock code={code} copyLabel="Copiar comando" />);
    expect(screen.getByRole('button', { name: 'Copiar comando' })).toBeTruthy();
  });

  it('código vazio renderiza um bloco vazio sem erro', () => {
    const { container } = render(<CodeBlock code="" />);
    expect(container.querySelector('pre')).toBeTruthy();
    expect(container.querySelector('code')?.textContent).toBe('');
  });

  it('sem violação de axe', async () => {
    const { container } = render(<CodeBlock code={code} caption="Exemplo" lineNumbers maxLines={2} highlightLines={[1]} />);
    expect((await axe.run(container)).violations).toEqual([]);
  });
});
