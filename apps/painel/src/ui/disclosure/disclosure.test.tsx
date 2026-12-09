import { afterEach, describe, expect, it, vi } from 'vitest';
import axe from 'axe-core';
import css from './disclosure.module.css?raw';
import { createRef } from 'react';
import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { contrastRatio } from '../../theme/contrast';
import { dark, light } from '../../theme/tokens';
import { Disclosure } from './disclosure';

afterEach(cleanup);

async function violacoes(container: HTMLElement) {
  const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
  return resultado.violations.map((violacao) => violacao.id);
}

function getDetails(container: HTMLElement): HTMLDetailsElement {
  const details = container.querySelector('details');
  if (!details) throw new Error('details não encontrado');
  return details;
}

describe('Disclosure', () => {
  it('mostra um details nativo com o summary como título', () => {
    const { container } = render(
      <Disclosure title="Dica" icon={<svg data-testid="ico" />} tone="accent">
        Corpo
      </Disclosure>,
    );
    const details = getDetails(container);
    expect(details.querySelector('summary')?.textContent).toContain('Dica');
    expect(screen.getByTestId('ico').closest('[aria-hidden="true"]')).not.toBeNull();
    expect(details.className).toMatch(/accent/);
  });

  it('abre e fecha no modo livre por clique e teclado', async () => {
    const user = userEvent.setup();
    const onOpenChange = vi.fn();
    const { container } = render(
      <Disclosure title="Dica" onOpenChange={onOpenChange}>
        Corpo
      </Disclosure>,
    );
    const details = getDetails(container);
    const summary = screen.getByText('Dica');
    await user.click(summary);
    expect(details.open).toBe(true);
    await vi.waitFor(() => {
      expect(onOpenChange).toHaveBeenLastCalledWith(true);
    });
    summary.closest('summary')?.focus();
    await user.keyboard('{Enter}');
    expect(details.open).toBe(false);
    await user.keyboard(' ');
    expect(details.open).toBe(true);
    await vi.waitFor(() => {
      expect(onOpenChange).toHaveBeenCalledTimes(3);
    });
    expect(onOpenChange.mock.calls.map((c: unknown[]) => c[0])).toEqual([true, false, true]);
  });

  it('respeita defaultOpen', () => {
    const { container } = render(
      <Disclosure title="Dica" defaultOpen>
        Corpo
      </Disclosure>,
    );
    expect(getDetails(container).open).toBe(true);
  });

  it('fica como recebido quando controlado', async () => {
    const user = userEvent.setup();
    const onOpenChange = vi.fn();
    const { container, rerender } = render(
      <Disclosure title="Dica" open onOpenChange={onOpenChange}>
        Corpo
      </Disclosure>,
    );
    await user.click(screen.getByText('Dica'));
    expect(onOpenChange).toHaveBeenCalledWith(false);
    expect(getDetails(container).open).toBe(true);
    rerender(
      <Disclosure title="Dica" open={false} onOpenChange={onOpenChange}>
        Corpo
      </Disclosure>,
    );
    expect(getDetails(container).open).toBe(false);
  });

  it('mantém o open recebido sem onOpenChange', async () => {
    const user = userEvent.setup();
    const { container } = render(
      <Disclosure title="Dica" open>
        Corpo
      </Disclosure>,
    );
    await user.click(screen.getByText('Dica'));
    expect(getDetails(container).open).toBe(true);
    container.querySelector('summary')?.focus();
    await user.keyboard('{Enter}');
    expect(getDetails(container).open).toBe(true);
  });

  it('não tem violação de acessibilidade no axe', async () => {
    const { container } = render(
      <>
        <Disclosure title="Aberto" defaultOpen>
          Corpo
        </Disclosure>
        <Disclosure title="Fechado">Corpo</Disclosure>
      </>,
    );
    expect(await violacoes(container)).toEqual([]);
  });

  it('repassa className, style, atributos data e ref ao details', () => {
    const ref = createRef<HTMLDetailsElement>();
    const { container } = render(
      <Disclosure title="Dica" ref={ref} className="extra" style={{ color: 'red' }} data-x="1">
        Corpo
      </Disclosure>,
    );
    const details = getDetails(container);
    expect(ref.current).toBe(details);
    expect(details.className).toContain('extra');
    expect(details.style.color).toBe('red');
    expect(details.getAttribute('data-x')).toBe('1');
  });

  it('mantém o summary com pelo menos 44 px de altura', () => {
    expect(css).toMatch(/\.summary\s*\{[^}]*min-height:\s*calc\(var\(--space\) \* 11\)/);
  });

  it('anima só com tokens de movimento e para com movimento reduzido', () => {
    const transitions = css.match(/transition:[^;]+;/g) ?? [];
    expect(transitions.length).toBeGreaterThan(0);
    for (const t of transitions.filter((x) => !x.includes('none'))) {
      expect(t).toContain('var(--motion-');
    }
    expect(css).toMatch(/@media \(prefers-reduced-motion: reduce\)[\s\S]*transition:\s*none/);
  });

  it('cumpre AA nos fundos dos tons nos dois temas', () => {
    for (const tokens of [light, dark]) {
      expect(contrastRatio(tokens.accent, tokens.accentSoft)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(tokens.warning, tokens.warningSoft)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(tokens.info, tokens.infoSoft)).toBeGreaterThanOrEqual(4.5);
      expect(contrastRatio(tokens.text, tokens.surface)).toBeGreaterThanOrEqual(4.5);
    }
  });
});
