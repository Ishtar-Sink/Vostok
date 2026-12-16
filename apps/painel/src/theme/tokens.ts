// Origem: identidade A2 (docs/estudos/prototipo-redesign-a2.html); no tema escuro, a paleta de docs/estudos/modo-escuro.md.
// Fonte única; nenhum app redeclara cor, raio ou espaço.

export const light = {
  bg: '#F6F5F9',
  bgElevated: '#FAF8FE',
  surface: '#FFFFFF',
  surfaceMuted: '#F0EEF5',
  surfaceHover: '#E1DAF2',
  border: '#DEDBE7',
  borderStrong: '#8E7FBD',

  elevation1: '#FFFFFF',
  elevation2: '#FFFFFF',
  elevation3: '#FFFFFF',

  primary: '#6D28D9',
  primaryHover: '#5B21B6',
  primaryBright: '#A855F7',
  primarySoft: '#EBE0FD',
  primaryOn: '#FFFFFF',

  accent: '#0E7490',
  accentFill: '#06B6D4',
  accentBright: '#22D3EE',
  accentSoft: '#D8F1F6',

  text: '#1A1230',
  textMuted: '#4F4469',
  textFaint: '#6E6787',

  success: '#047857',
  successSoft: '#D9F3E7',
  warning: '#92400E',
  warningSoft: '#FCEFCF',
  danger: '#BE123C',
  dangerSoft: '#FDE2E9',
  info: '#0369A1',
  infoSoft: '#DAEEFB',
  mark: '#FDE68A',

  shadowSm: '0 1px 2px rgba(42, 24, 96, 0.08)',
  shadowMd: '0 4px 12px rgba(42, 24, 96, 0.10), 0 1px 3px rgba(42, 24, 96, 0.06)',
  shadowLg: '0 18px 44px rgba(42, 24, 96, 0.20), 0 4px 12px rgba(42, 24, 96, 0.08)',
} as const;

export const dark = {
  bg: '#09070F',
  bgElevated: '#110B21',
  surface: '#181230',
  surfaceMuted: '#1D1530',
  surfaceHover: '#261E4A',
  border: '#4A3F7D',
  borderStrong: '#6B5FA3',

  elevation1: '#181230',
  elevation2: '#261E4A',
  elevation3: '#352A62',

  primary: '#B79CFF',
  primaryHover: '#C4B5FD',
  primaryBright: '#C084FC',
  primarySoft: '#2D2060',
  primaryOn: '#0C0A14',

  accent: '#56D6EF',
  accentFill: '#06B6D4',
  accentBright: '#67E8F9',
  accentSoft: '#0F3A4A',

  text: '#F6F3FF',
  textMuted: '#C3B9DE',
  textFaint: '#A399C4',

  success: '#4ADE9D',
  successSoft: '#0F3A2C',
  warning: '#FBBF24',
  warningSoft: '#3D2C0A',
  danger: '#FF7B93',
  dangerSoft: '#4A1526',
  info: '#4CC2FF',
  infoSoft: '#0E3450',
  mark: '#6B4F0A',

  shadowSm: '0 1px 2px rgba(0, 0, 0, 0.45)',
  shadowMd: '0 6px 16px rgba(0, 0, 0, 0.50), 0 0 0 1px rgba(167, 139, 250, 0.08)',
  shadowLg: '0 22px 52px rgba(0, 0, 0, 0.65), 0 0 0 1px rgba(167, 139, 250, 0.14)',
} as const;

export const radii = { sm: 8, md: 10, lg: 14, xl: 20, pill: 999 } as const;

/** Grade de 4px. */
export const space = (n: number): number => n * 4;

export const fontSizes = {
  xs: 12,
  sm: 13,
  md: 14,
  base: 16,
  lg: 18,
  xl: 21,
  xxl: 30,
  xxxl: 36,
} as const;

/** Escala de espaçamento do protótipo (`--s1` a `--s10`), em múltiplos de 4 px. */
export const spacing = { unit: 4, steps: [1, 2, 3, 4, 5, 6, 8, 10] } as const;

export const motion = {
  fast: 120,
  base: 200,
  slow: 320,
  ease: {
    standard: 'cubic-bezier(0.4, 0, 0.2, 1)',
    enter: 'cubic-bezier(0, 0, 0.2, 1)',
    exit: 'cubic-bezier(0.4, 0, 1, 1)',
    linear: 'linear',
  },
} as const;

export const gradients = {
  brand: ['#7C3AED', '#06B6D4'],
  deep: ['#6D28D9', '#7C3AED'],
  calm: ['#F3EBFF', '#E0F7FB'],
} as const;

export const fonts = {
  display: "'Outfit', -apple-system, BlinkMacSystemFont, 'Segoe UI', system-ui, sans-serif",
  body: "'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', system-ui, sans-serif",
  mono: "ui-monospace, 'Cascadia Code', 'SF Mono', Consolas, 'Liberation Mono', monospace",
} as const;

export const focusRing = '0 0 0 3px color-mix(in srgb, var(--primary) 45%, transparent)';

export const sizes = { sidebar: 264, tapMin: 32, tapMinMobile: 44, targetMin: 24 } as const;

export const breakpoints = { md: 720, sm: 480, min: 360 } as const;

/** Pesos de fonte compartilhados pelos componentes. */
export const fontWeights = { semibold: 600, bold: 700, extrabold: 800 } as const;

/** Alturas de linha compartilhadas pelos componentes. */
export const lineHeights = { tight: 1.1, relaxed: 1.6 } as const;

/** Camadas de empilhamento dos componentes flutuantes. */
export const zIndex = { dropdown: 40, popover: 45, toast: 200 } as const;
