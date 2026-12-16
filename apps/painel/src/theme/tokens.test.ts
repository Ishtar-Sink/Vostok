import { describe, expect, it } from 'vitest';
import appCss from '../app.css?raw';
import { blockOf } from './css-blocks';
import { contrastRatio } from './contrast';
import tokensCss from './tokens.css?raw';
import { dark, focusRing, light, radii, sizes } from './tokens';

const claro = blockOf(tokensCss, "[data-theme='light']");
const escuro = blockOf(tokensCss, "[data-theme='dark']");
const base = blockOf(tokensCss, ':root');

const ESTADOS = ['primary', 'accent', 'success', 'warning', 'danger', 'info'] as const;
const TEXTOS = ['text', 'textMuted', 'textFaint'] as const;
const FUNDOS = ['bg', 'surface', 'surfaceMuted'] as const;
const TOKENS_POR_TEMA = 31;

describe('tokens da identidade A2', () => {
  it('o tema claro segue os valores do A2', () => {
    expect(claro['--bg']).toBe('#f6f5f9');
    expect(claro['--surface-muted']).toBe('#f0eef5');
    expect(claro['--border']).toBe('#dedbe7');
    expect(claro['--text-faint']).toBe('#6e6787');
    expect(claro['--border-strong']).toBe('#8e7fbd');
    expect(base['--radius-md']).toBe('10px');
    expect(base['--radius-lg']).toBe('14px');
    expect(base['--radius-xl']).toBe('20px');
  });

  it('tokens.ts espelha tokens.css nos dois temas', () => {
    const pares = [
      [light, claro],
      [dark, escuro],
    ] as const;
    for (const [tema, bloco] of pares) {
      let conferidos = 0;
      for (const [nome, valor] of Object.entries(tema)) {
        if (!valor.startsWith('#')) continue;
        const token =
          '--' +
          nome
            .replace(/([A-Z])/g, '-$1')
            .replace(/(\d)/, '-$1')
            .toLowerCase();
        expect(bloco[token], token).toBe(valor.toLowerCase());
        conferidos++;
      }
      expect(conferidos).toBe(TOKENS_POR_TEMA);
    }
    expect(radii.md).toBe(10);
    expect(radii.lg).toBe(14);
    expect(radii.xl).toBe(20);
  });

  it('--mark existe nos dois temas e o texto sobre ele tem contraste AA', () => {
    expect(claro['--mark']).toBe('#fde68a');
    expect(escuro['--mark']).toBe('#6b4f0a');
    expect(contrastRatio(light.text, light.mark)).toBeGreaterThanOrEqual(4.5);
    expect(contrastRatio(dark.text, dark.mark)).toBeGreaterThanOrEqual(4.5);
  });

  it('texto e cores de estado têm contraste AA nos dois temas', () => {
    const temas = { light, dark };
    for (const [nome, tema] of Object.entries(temas)) {
      const exige = (a: string, b: string, minimo: number) => {
        const razao = contrastRatio(a, b);
        expect(razao, `${nome} ${a} sobre ${b}`).toBeGreaterThanOrEqual(minimo);
      };
      for (const texto of TEXTOS) for (const fundo of FUNDOS) exige(tema[texto], tema[fundo], 4.5);
      for (const estado of ESTADOS) {
        exige(tema[estado], tema.surface, 4.5);
        exige(tema[estado], tema.bg, 4.5);
        exige(tema[estado], tema[`${estado}Soft`], 4.5);
      }
      exige(tema.primaryOn, tema.primary, 4.5);
      exige(tema.borderStrong, tema.surface, 3);
      exige(tema.borderStrong, tema.bg, 3);
    }
  });

  it('os tokens seguem o tema do atributo, nunca o do sistema', () => {
    expect(tokensCss).not.toMatch(/prefers-color-scheme/);
    expect(escuro['--bg']).not.toBe(claro['--bg']);
    expect(appCss).toMatch(/html\[data-theme='dark'\]\s*\{\s*color-scheme:\s*dark;/);
  });

  it('o painel traz anel de foco, alvo mínimo, barra lateral e fonte por nível de título', () => {
    expect(base['--focus-ring']).toBe('0 0 0 3px color-mix(in srgb, var(--primary) 45%, transparent)');
    expect(focusRing).toBe(base['--focus-ring']);
    expect(base['--tap-min']).toBe('32px');
    expect(sizes.tapMin).toBe(32);
    expect(blockOf(tokensCss, ':root', '(max-width: 719.98px)')['--tap-min']).toBe('44px');
    expect(sizes.tapMinMobile).toBe(44);
    expect(base['--target-min']).toBe('24px');
    expect(sizes.targetMin).toBe(24);
    expect(base['--sidebar-w']).toBe('264px');
    expect(sizes.sidebar).toBe(264);
    expect(appCss).toMatch(/h1,\s*h2\s*\{\s*font-family:\s*var\(--font-display\);\s*\}/);
    expect(appCss).toMatch(/h3,\s*h4\s*\{\s*font-family:\s*var\(--font-body\);\s*\}/);
    expect(appCss).toMatch(/:focus-visible\s*\{[^}]*box-shadow:\s*var\(--focus-ring\)/);
  });
});
