/// <reference types="vite/client" />
import { describe, expect, it } from 'vitest';

const SOURCES: Record<string, string> = import.meta.glob(['../features/**/*.{ts,tsx}', '../layout/**/*.{ts,tsx}', './**/*.{ts,tsx}', '!../**/*.test.{ts,tsx}', '!./**/*.test.{ts,tsx}'], {
  query: '?raw',
  import: 'default',
  eager: true,
});

/** Trechos da coluna "Antes" da tabela da seção 3.8 do estudo de UX. */
const BEFORE = [
  'itens esperam você',
  'O agente está parado',
  'Ele só volta a andar',
  'Decisões suas',
  'Andando sem você',
  'Nada a fazer aqui agora',
  'Ver e responder',
  'Nada espera você',
  'Quando o agente precisar',
  'em Trabalho`',
  'Os mesmos itens em três vistas',
  'Só o que espera você',
  'Espera você',
  'uma linha por spec',
  'Nada com esses filtros',
  'Nenhum item passa nos filtros',
  'Sua vez',
  'O agente espera a sua conferência',
  'Leia o documento e responda',
  'O projeto anda sem você',
  'falta refinar',
  'Ainda sem tarefas',
  'As tarefas aparecem depois',
  'Sem evidências ainda',
  'Elas aparecem aqui quando',
  'mas nada a conferir',
  'Tudo conferido: o agente',
  'terminada: ',
  'Está errado se',
  'O que está errado?',
  'O agente usa o seu texto',
  'Conferência quase no fim',
  'ficou para depois',
  'continuam esperando você',
  'Conferência terminada',
  'Falta um passo',
  'Voltar ao Início (',
  'Nada a conferir',
  'espera a sua conferência',
  'Destino único das preferências',
  'cole no chat',
];

const found = (text: string) => Object.keys(SOURCES).filter((path) => SOURCES[path].includes(text));

describe('tom dos textos', () => {
  it('a busca lê os arquivos das telas, do layout e do compartilhado', () => {
    const paths = Object.keys(SOURCES);
    for (const part of ['features/home/home-page.tsx', 'features/conference/conference-end.tsx', 'layout/active-list.tsx', './attention.ts']) {
      expect(paths.some((path) => path.endsWith(part))).toBe(true);
    }
    expect(paths.some((path) => path.includes('.test.'))).toBe(false);
  });

  it.each(BEFORE)('nenhuma tela usa o texto antigo "%s"', (text) => {
    expect(found(text)).toEqual([]);
  });

  it('nenhuma tela se dirige ao usuário', () => {
    expect(Object.keys(SOURCES).filter((path) => /você|\bseu aval\b/i.test(SOURCES[path]))).toEqual([]);
  });
});
