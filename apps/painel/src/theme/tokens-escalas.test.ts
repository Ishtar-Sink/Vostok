import { describe, expect, it } from 'vitest';
import { fontWeights, lineHeights, zIndex } from './tokens';
import css from './tokens.css?raw';

describe('escalas compartilhadas', () => {
  it('o CSS traz os pesos de fonte do TS', () => {
    for (const [nome, valor] of Object.entries(fontWeights)) {
      expect(css).toContain(`--font-weight-${nome}: ${String(valor)};`);
    }
  });

  it('o CSS traz as alturas de linha do TS', () => {
    for (const [nome, valor] of Object.entries(lineHeights)) {
      expect(css).toContain(`--line-height-${nome}: ${String(valor)};`);
    }
  });

  it('o CSS traz as camadas do TS', () => {
    for (const [nome, valor] of Object.entries(zIndex)) {
      expect(css).toContain(`--z-${nome}: ${String(valor)};`);
    }
  });

  it('os valores batem com os de reserva já usados', () => {
    expect(fontWeights).toEqual({ semibold: 600, bold: 700, extrabold: 800 });
    expect(lineHeights).toEqual({ tight: 1.1, relaxed: 1.6 });
    expect(zIndex).toEqual({ dropdown: 40, popover: 45, toast: 200 });
  });
});
