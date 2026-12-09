import { afterEach, describe, expect, it, vi } from 'vitest';
import axe from 'axe-core';
import { createRef } from 'react';
import { cleanup, render, screen } from '@testing-library/react';
import {
  AlertTriangleIcon,
  CircleAlertIcon,
  CircleCheckIcon,
  InfoIcon,
  LightbulbIcon,
} from './callout.icons';
import { contrastRatio } from '../../theme/contrast';
import { dark, light } from '../../theme/tokens';
import { Callout } from './callout';
import { TONE_ICONS } from './callout.constants';

afterEach(cleanup);

async function violacoes(container: HTMLElement) {
  const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
  return resultado.violations.map((violacao) => violacao.id);
}

const TONES = ['neutral', 'accent', 'info', 'success', 'warning', 'danger'] as const;

describe('Callout', () => {
  it.each(TONES)('mostra o tom %s com fundo suave e ícone', (tone) => {
    const { container } = render(<Callout tone={tone}>Texto</Callout>);
    const aside = container.querySelector('aside');
    const svg = aside?.querySelector('svg');
    const Expected = TONE_ICONS[tone];
    expect(aside?.className).toMatch(new RegExp(tone));
    expect(svg?.getAttribute('aria-hidden')).toBe('true');
    const reference = render(<Expected />).container.querySelector('svg');
    expect(svg?.innerHTML).toBe(reference?.innerHTML);
  });

  it('liga cada tom ao seu ícone padrão', () => {
    expect(TONE_ICONS.neutral).toBe(InfoIcon);
    expect(TONE_ICONS.info).toBe(InfoIcon);
    expect(TONE_ICONS.accent).toBe(LightbulbIcon);
    expect(TONE_ICONS.success).toBe(CircleCheckIcon);
    expect(TONE_ICONS.warning).toBe(AlertTriangleIcon);
    expect(TONE_ICONS.danger).toBe(CircleAlertIcon);
  });

  it('aceita um ícone próprio e o remove com false', () => {
    const { container, rerender } = render(
      <Callout icon={<span data-testid="meu" />}>Texto</Callout>,
    );
    expect(screen.getByTestId('meu')).toBeTruthy();
    expect(container.querySelector('svg')).toBeNull();
    rerender(
      <Callout tone="warning" icon={false} title="Armadilha">
        Texto
      </Callout>,
    );
    expect(container.querySelector('svg')).toBeNull();
    expect(screen.getByText('Armadilha')).toBeTruthy();
    expect(container.querySelector('aside')?.className).toMatch(/warning/);
  });

  it('mostra a ação no fim', () => {
    render(<Callout action={<button>Fazer backup</button>}>Texto</Callout>);
    const text = screen.getByText('Texto');
    const button = screen.getByRole('button', { name: 'Fazer backup' });
    expect(text.compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('nomeia o aside pelo título', () => {
    render(<Callout title="Armadilha">Texto</Callout>);
    expect(screen.getByRole('complementary', { name: 'Armadilha' })).toBeTruthy();
  });

  it('vira status educado só com live="polite"', () => {
    const { rerender } = render(<Callout>Texto</Callout>);
    expect(screen.queryByRole('status')).toBeNull();
    expect(screen.getByRole('complementary')).toBeTruthy();
    rerender(<Callout live="polite">Texto</Callout>);
    expect(screen.getByRole('status')).toBeTruthy();
  });

  it('não tem violação de acessibilidade no axe em nenhum tom', async () => {
    const { container } = render(
      <div>
        {TONES.map((tone) => (
          <Callout key={tone} tone={tone} title={`Título ${tone}`} action={<button>Ok</button>}>
            Texto
          </Callout>
        ))}
      </div>,
    );
    expect(await violacoes(container)).toEqual([]);
  });

  it('repassa className, style, atributos data e ref ao aside', () => {
    const ref = createRef<HTMLElement>();
    render(
      <Callout ref={ref} className="extra" style={{ margin: 3 }} data-x="1">
        Texto
      </Callout>,
    );
    const aside = screen.getByRole('complementary');
    expect(ref.current).toBe(aside);
    expect(aside.className).toContain('extra');
    expect(aside.style.margin).toBe('3px');
    expect(aside.getAttribute('data-x')).toBe('1');
  });

  it('cumpre AA em todos os tons nos dois temas', () => {
    for (const theme of [light, dark]) {
      for (const tone of ['accent', 'info', 'success', 'warning', 'danger'] as const) {
        const soft = theme[`${tone}Soft`];
        expect(contrastRatio(theme[tone], soft)).toBeGreaterThanOrEqual(4.5);
        expect(contrastRatio(theme.text, soft)).toBeGreaterThanOrEqual(4.5);
      }
      expect(contrastRatio(theme.text, theme.surfaceMuted)).toBeGreaterThanOrEqual(4.5);
    }
  });
});
