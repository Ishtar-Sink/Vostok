import { describe, expect, it } from 'vitest';
import settingsCss from '../features/settings/settings-page.module.css?raw';
import { blockOf, ruleBlocks } from '../theme/css-blocks';
import layoutCss from './layout.module.css?raw';

// O jsdom não calcula layout: as travas leem as regras do CSS que fazem o alinhamento.
describe('trilha e barras da página', () => {
  it('cada item da trilha fica centralizado na vertical na barra do topo', () => {
    const item = ruleBlocks(layoutCss)
      .filter((block) => block.media === null && block.selectors.join(', ') === ".trail :is(a, [aria-current='page'])")
      .reduce((joined, block) => ({ ...joined, ...block.declarations }), {} as Record<string, string>);
    expect(item['flex-direction']).toBe('column');
    expect(item['justify-content']).toBe('center');
  });

  it('a trilha não corta o menu dos níveis escondidos', () => {
    const trail = blockOf(layoutCss, '.trail');
    expect(trail.overflow).toBeUndefined();
    expect(trail['min-width']).toBe('0');
  });

  it('a página expõe o respiro e a largura para as barras de borda a borda', () => {
    const page = blockOf(layoutCss, '.page');
    expect(page['container-type']).toBe('inline-size');
    expect(page.padding).toBe('var(--page-pad)');
    expect(page['--page-pad']).toBe('var(--s6)');
    expect(blockOf(layoutCss, '.page', '(max-width: 719px)')['--page-pad']).toBe('var(--s4)');
  });

  it('a barra de salvar das configurações vai da barra lateral à borda direita', () => {
    const actions = blockOf(settingsCss, '.actions');
    expect(actions['--bleed']).toBe('calc(var(--page-pad, var(--s6)) + max(0px, (100cqi - 1440px) / 2))');
    expect(actions['margin-inline']).toBe('calc(var(--bleed) * -1)');
    expect(actions.padding).toBe('var(--s3) var(--bleed)');
    expect(blockOf(settingsCss, '.actions', '(max-width: 760px)')['padding-right']).toBe('var(--bleed)');
  });
});
