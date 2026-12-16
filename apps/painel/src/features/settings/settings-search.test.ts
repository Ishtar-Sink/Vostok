import { describe, expect, it } from 'vitest';
import { markRanges, searchSettings } from './settings-search';
import { SETTINGS_FIXTURE } from './settings-fixture';

const keysOf = (query: string) => searchSettings(SETTINGS_FIXTURE, query).groups.flatMap((group) => group.keys.map((key) => key.chave));

describe('busca das configurações', () => {
  it('ignora acento e caixa: horario acha horário', () => {
    expect(keysOf('horario')).toEqual(['documents.cutoff_hour']);
    expect(keysOf('HORÁRIO')).toEqual(['documents.cutoff_hour']);
  });

  it('exige todas as palavras, em qualquer ordem e em campos diferentes', () => {
    expect(keysOf('rodadas revisao').sort()).toEqual(['main.review_rounds.plan', 'main.review_rounds.spec']);
    expect(keysOf('revisao rodadas').sort()).toEqual(keysOf('rodadas revisao').sort());
    expect(keysOf('rodadas ficção')).toEqual([]);
  });

  it('olha o nome, a chave, a descrição, a categoria e o subgrupo', () => {
    expect(keysOf('limite de decisoes')).toContain('autonomy.max_decisions');
    expect(keysOf('autonomy.max')).toContain('autonomy.max_decisions');
    expect(keysOf('Ajuda de Limite')).toContain('autonomy.max_decisions');
    expect(keysOf('evidencias')).toContain('tasks.copy_evidence');
    expect(keysOf('voltas')).toContain('loops.limits.portao-repetido');
  });

  it('acha as chaves do Avançado e as de fora do catálogo', () => {
    expect(keysOf('portao')).toContain('loops.limits.portao-repetido');
    expect(keysOf('extra_do_usuario')).toEqual(['tasks.extra_do_usuario']);
  });

  it('as categorias com uma essencial vêm antes das só com Avançado, e o empate segue a ordem da API', () => {
    const names = searchSettings(SETTINGS_FIXTURE, 'porta').groups.map((group) => group.name);
    expect(names.slice(0, 2)).toEqual(['Painel e projeto', 'Condução']);
    const onlyAdvanced = searchSettings(SETTINGS_FIXTURE, 'decomposicao').groups.map((group) => group.name);
    expect(onlyAdvanced).toEqual(['Revisões']);
    const mixed = searchSettings(SETTINGS_FIXTURE, 'o').groups.map((group) => group.essential.length > 0);
    expect(mixed).toEqual([...mixed].sort((a, b) => Number(b) - Number(a)));
  });

  it('dentro da categoria as essenciais vêm antes e o Avançado vem por subgrupo', () => {
    const group = searchSettings(SETTINGS_FIXTURE, 'rodadas').groups[0];
    expect(group?.essential.map((key) => key.chave)).toEqual(['main.review_rounds.spec', 'main.review_rounds.plan']);
    expect(group?.advanced.map((item) => item.subgroup)).toEqual(['Rodadas das etapas do projeto']);
  });

  it('conta os resultados por categoria, com zero nas sem resultado', () => {
    const result = searchSettings(SETTINGS_FIXTURE, 'rodadas');
    expect(Object.keys(result.counts)).toHaveLength(9);
    expect(result.counts['Revisões']).toBe(3);
    expect(result.counts['Execução']).toBe(0);
    expect(Object.values(result.counts).reduce((a, b) => a + b, 0)).toBe(result.total);
  });

  it('busca vazia ou só de espaços não procura', () => {
    for (const query of ['', '   ']) {
      const result = searchSettings(SETTINGS_FIXTURE, query);
      expect(result.terms).toEqual([]);
      expect(result.total).toBe(0);
      expect(result.groups).toEqual([]);
    }
  });

  it('porta traz a porta do painel antes de Portão repetido', () => {
    const result = searchSettings(SETTINGS_FIXTURE, 'porta');
    expect(result.groups[0]?.name).toBe('Painel e projeto');
    expect(result.groups[0]?.essential[0]?.chave).toBe('main.panel_port');
    const conducao = result.groups.find((group) => group.name === 'Condução');
    expect(result.groups.indexOf(conducao!)).toBeGreaterThan(0);
    expect(conducao?.advanced[0]?.subgroup).toBe('Voltas');
    expect(conducao?.advanced[0]?.keys[0]?.chave).toBe('loops.limits.portao-repetido');
  });

  it('marca os trechos achados sem acento e sem caixa, mantendo o texto original', () => {
    expect(markRanges('Horário de corte', ['horario'])).toEqual([
      { text: 'Horário', marked: true },
      { text: ' de corte', marked: false },
    ]);
  });

  it('o trecho marcado cobre letras com acento por inteiro', () => {
    expect(markRanges('Condução', ['conducao'])).toEqual([{ text: 'Condução', marked: true }]);
  });
});
