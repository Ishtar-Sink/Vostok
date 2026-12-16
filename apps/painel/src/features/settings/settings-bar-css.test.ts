import { describe, expect, it } from 'vitest';
import backToTopCss from '../../shared/back-to-top.module.css?raw';
import { blockOf, ruleBlocks } from '../../theme/css-blocks';
import tokensCss from '../../theme/tokens.css?raw';
import markCss from './search-mark.module.css?raw';
import navCss from './settings-nav.module.css?raw';
import pageCss from './settings-page.module.css?raw';
import categoryCss from './settings-category.module.css?raw';
import fieldCss from './setting-field.module.css?raw';
import resultsCss from './settings-results.module.css?raw';
import searchCss from './settings-search-field.module.css?raw';
import barCss from './settings-savebar.module.css?raw';
import touchCss from './settings-touch.module.css?raw';

const SMALL = 'max-width: 719.98px';
const SMALL_QUERY = `(${SMALL})`;

describe('CSS da busca e da barra de salvar', () => {
  it('a tela preenche a altura da janela para a barra ficar no pé', () => {
    const screen = blockOf(pageCss, '.screen');
    expect(screen.display).toBe('flex');
    expect(screen['flex-direction']).toBe('column');
    expect(screen['min-height']).toBe('calc(100dvh - var(--space) * 14 - var(--space) / 4 - 2 * var(--page-pad, var(--s6)))');
    expect(blockOf(pageCss, '.screen', SMALL_QUERY)['min-height']).toBe(
      'calc(100dvh - var(--space) * 14 - var(--space) / 4 - var(--space) * 14 - env(safe-area-inset-bottom) - 2 * var(--page-pad, var(--s4)))',
    );
    expect(blockOf(pageCss, '.screen > .layout').flex).toBe('1');
  });

  it('a barra é sticky no pé, sem margem embaixo e de borda a borda', () => {
    const bar = blockOf(barCss, '.bar');
    expect(bar.position).toBe('sticky');
    expect(bar.bottom).toBe('0');
    expect(bar.margin).toBe('0 calc(var(--bleed) * -1) calc(var(--page-pad, var(--s6)) * -1)');
    expect(bar['--bleed']).toBe('calc(var(--page-pad, var(--s6)) + max(0px, (100cqi - 1440px) / 2))');
    expect(bar.background).toBe('var(--surface)');
  });

  it('em 400 px a barra sobe acima da navegação do pé e os botões ficam do tamanho do toque', () => {
    expect(blockOf(barCss, '.bar', SMALL_QUERY).bottom).toBe('calc(var(--space) * 14 + env(safe-area-inset-bottom))');
    expect(blockOf(barCss, '.bar button')).not.toHaveProperty('flex');
  });

  it('a lista vira faixa com rolagem lateral nas pílulas de 44 px', () => {
    expect(blockOf(navCss, ".nav[data-variant='pills']")['overflow-x']).toBe('auto');
    expect(blockOf(navCss, ".nav[data-variant='pills'] .item")['min-height']).toBe('var(--tap-min)');
    expect(blockOf(tokensCss, ':root', SMALL_QUERY)['--tap-min']).toBe('44px');
  });

  it('a marca usa o token --mark e o texto da cor do tema', () => {
    const mark = blockOf(markCss, '.mark');
    expect(mark.background).toBe('var(--mark)');
    expect(mark.color).toBe('var(--text)');
  });

  it('o último item tem folga antes da barra', () => {
    expect(blockOf(pageCss, '.layout')['margin-bottom']).toBe('var(--s6)');
  });

  it('a barra não corta as caixas de confirmação', () => {
    const bar = blockOf(barCss, '.bar');
    expect(bar).not.toHaveProperty('clip-path');
    expect(bar).not.toHaveProperty('overflow');
  });

  it('em 400 px o Ir ao campo tem pelo menos 44 px', () => {
    expect(blockOf(barCss, '.jump', SMALL_QUERY)['min-height']).toBe('var(--tap-min)');
  });

  it('em 400 px o botão Voltar ao topo tem alvo de 44 px', () => {
    expect(blockOf(backToTopCss, '.toTop', SMALL_QUERY)['min-height']).toBe('var(--tap-min)');
  });

  it('a lista tem três colunas na busca, com o ponto e a contagem cada um na sua', () => {
    expect(blockOf(navCss, '.nav .item[data-counted]')['grid-template-columns']).toBe('minmax(0, 1fr) auto auto');
    const dot = blockOf(navCss, '.dot');
    const hits = blockOf(navCss, '.hits');
    expect(dot['grid-column']).toBe('2');
    expect(hits['grid-column']).toBe('3');
    expect(dot['grid-row']).toBe('1 / 3');
    expect(hits['grid-row']).toBe('1 / 3');
  });

  it('o botão Voltar ao topo sobe pela altura da barra', () => {
    expect(blockOf(backToTopCss, '.toTop').bottom).toContain('var(--page-bar-height, 0px)');
    expect(blockOf(backToTopCss, '.toTop', SMALL_QUERY).bottom).toBe('calc(16px + var(--space) * 14 + env(safe-area-inset-bottom) + var(--page-bar-height, 0px))');
  });

  it('em 400 px campo, botão e interruptor do campo, da barra e dos resultados têm pelo menos 44 px', () => {
    const rule = ruleBlocks(touchCss).find((block) => block.media === SMALL_QUERY);
    expect(rule?.selectors.join(' ')).toContain("[role='switch']");
    expect(rule?.declarations['min-height']).toBe('var(--tap-min)');
    expect(rule?.declarations['min-width']).toBe('var(--tap-min)');
  });

  it('a busca tem 44 px também em 1280 px e encosta 20 px na descrição', () => {
    expect(blockOf(searchCss, '.search .searchInput')['min-height']).toBe('44px');
    expect(blockOf(searchCss, '.search')['margin']).toBe('0 0 var(--s5)');
  });

  it('a contagem zero da lista fica esmaecida e o item tem 12 px de respiro lateral', () => {
    expect(blockOf(navCss, ".nav .item[data-empty='true'] .hits").color).toBe('var(--text-faint)');
    expect(blockOf(navCss, '.nav .item')['padding-inline']).toBe('var(--s3)');
    expect(blockOf(navCss, '.nav .item[data-counted]')['column-gap']).toBe('0');
  });

  it('o estado vazio anula a borda tracejada e centraliza lupa, título de 21 px e texto de 440 px', () => {
    expect(blockOf(resultsCss, '.empty .emptyState').border).toBe('0');
    expect(blockOf(resultsCss, '.empty .emptyState > p:first-of-type')['font-size']).toBe('21px');
    expect(blockOf(resultsCss, '.empty .emptyState > p + p')['max-width']).toBe('440px');
    expect(blockOf(resultsCss, '.empty .icon').width).toBe('40px');
  });

  it('a barra liga Descartar em --text e esmaece Salvar em roxo', () => {
    expect(blockOf(barCss, '.bar .discard').color).toBe('var(--text)');
    expect(blockOf(barCss, '.bar .save:disabled').opacity).toBe('0.5');
    expect(blockOf(barCss, ".bar[data-state='invalid'] .text strong").color).toBe('inherit');
  });

  it('Alterado · Desfazer fica em 12 px, sublinhado, e em 400 px mantém 44 px', () => {
    const undo = blockOf(fieldCss, '.changed button');
    expect(undo['font-size']).toBe('12px');
    expect(undo['text-decoration']).toBe('underline');
    expect(blockOf(fieldCss, '.changed button', SMALL_QUERY)['min-height']).toBe('var(--tap-min)');
  });

  it('em 400 px as linhas, o cabeçalho e o Avançado têm 16 px de respiro lateral e as pílulas ficam a 8 px do cartão', () => {
    expect(blockOf(fieldCss, '.row', SMALL_QUERY)['padding-inline']).toBe('var(--s4)');
    expect(blockOf(categoryCss, '.header', SMALL_QUERY)['padding-inline']).toBe('var(--s4)');
    expect(blockOf(categoryCss, '.advanced .advancedToggle', SMALL_QUERY)['padding-inline']).toBe('var(--s4)');
    expect(blockOf(pageCss, '.layout', SMALL_QUERY).gap).toBe('0');
    expect(blockOf(searchCss, '.search', SMALL_QUERY).margin).toBe('calc(var(--s1) * -1) 0 var(--s3)');
  });

  it('nas pílulas com busca o nome e a contagem têm o espaço de --s2', () => {
    expect(blockOf(navCss, ".nav[data-variant='pills'] .item[data-counted]")['column-gap']).toBe('var(--s2)');
  });

  it('Abrir a categoria encosta na margem direita do cartão em 1280 px', () => {
    expect(blockOf(resultsCss, '.header button')['padding-inline']).toBe('0');
  });
});
