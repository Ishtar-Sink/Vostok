import { describe, expect, it } from 'vitest';
import estudo from '../../../../docs/estudos/modo-escuro.md?raw';
import { contrastRatio } from './contrast';
import { blockOf } from './css-blocks';
import tokensCss from './tokens.css?raw';

const escuro = blockOf(tokensCss, "[data-theme='dark']");
const TOKENS_DO_ESTUDO = 24;

function paleta(texto: string): Record<string, string> {
  const inicio = texto.indexOf('### Níveis por elevação');
  const fim = texto.indexOf('### Contraste de cada par');
  const resultado: Record<string, string> = {};
  for (const linha of texto.slice(inicio, fim).split('\n')) {
    if (!linha.startsWith('|')) continue;
    const colunas = linha.split('|').map((coluna) => coluna.trim());
    const nomes = colunas[2]?.match(/--[a-z0-9-]+/g);
    const valor = colunas[3]?.replace(/`/g, '');
    if (!nomes || !valor?.startsWith('#')) continue;
    for (const nome of nomes) resultado[nome] = valor;
  }
  return resultado;
}

const luminancia = (cor: string): number => contrastRatio(cor, '#000000');

describe('tokens escuros e a paleta do estudo', () => {
  it('os tokens escuros de tokens.css são os da paleta do estudo', () => {
    const esperados = paleta(estudo);
    expect(Object.keys(esperados).length).toBe(TOKENS_DO_ESTUDO);
    for (const [token, valor] of Object.entries(esperados)) {
      expect(escuro[token], token).toBe(valor);
    }
  });

  it('cada nível de elevação é mais claro que o anterior', () => {
    expect(luminancia(escuro['--elevation-1'])).toBeGreaterThan(luminancia(escuro['--bg']));
    expect(luminancia(escuro['--elevation-2'])).toBeGreaterThan(luminancia(escuro['--elevation-1']));
    expect(luminancia(escuro['--elevation-3'])).toBeGreaterThan(luminancia(escuro['--elevation-2']));
  });
});
