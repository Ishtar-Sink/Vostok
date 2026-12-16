import { describe, expect, it } from 'vitest';
import { anchorOf, groupsOf } from './settings-fields';
import { SETTINGS_FIXTURE } from './settings-fixture';

describe('settingsFields', () => {
  it('agrupa as chaves na ordem das categorias da API', () => {
    const groups = groupsOf(SETTINGS_FIXTURE);
    expect(groups.map((group) => group.name)).toEqual(['Painel e projeto', 'Agentes e modelos', 'Revisões', 'Condução', 'Execução', 'Evidências', 'Documentos finais', 'Memória e contexto', 'Pastas e formato']);
    for (const group of groups) {
      expect(group.keys.every((key) => key.categoria === group.name)).toBe(true);
      expect(group.anchor).toBe(SETTINGS_FIXTURE.categorias.find((item) => item.nome === group.name)?.ancora);
    }
    expect(groups.find((group) => group.name === 'Documentos finais')?.keys.map((key) => key.rotulo)).toEqual([
      'Tamanho máximo para embutir',
      'Nome da marca',
      'Cor principal da marca',
      'Fonte dos títulos',
      'Horário de corte',
    ]);
    expect(groups.find((group) => group.name === 'Pastas e formato')?.keys.map((key) => key.chave)).toEqual([
      'tasks.change_subsection',
      'specs.front_matter',
      'tasks.extra_do_usuario',
    ]);
  });

  it('acha a chave e a categoria da âncora', () => {
    expect(anchorOf(SETTINGS_FIXTURE, '#autonomy.max_decisions')).toEqual({ chave: 'autonomy.max_decisions', categoria: 'Condução', anchor: 'conducao', advanced: false });
    expect(anchorOf(SETTINGS_FIXTURE, '#tasks')).toEqual({ chave: null, categoria: 'Pastas e formato', anchor: 'formato', advanced: false });
    expect(anchorOf(SETTINGS_FIXTURE, '#documentos')).toEqual({ chave: null, categoria: 'Documentos finais', anchor: 'documentos', advanced: false });
    expect(anchorOf(SETTINGS_FIXTURE, '#documents.brand.name')).toEqual({ chave: 'documents.brand.name', categoria: 'Documentos finais', anchor: 'documentos', advanced: false });
    expect(anchorOf(SETTINGS_FIXTURE, '#context')).toBeNull();
    expect(anchorOf(SETTINGS_FIXTURE, '#nada')).toBeNull();
    expect(anchorOf(SETTINGS_FIXTURE, '')).toBeNull();
  });

  it('a categoria traz as essenciais e o Avançado por subgrupo na ordem do catálogo', () => {
    const group = groupsOf(SETTINGS_FIXTURE).find((item) => item.name === 'Condução');
    expect(group?.essential.map((key) => key.chave)).toEqual(['autonomy.max_decisions', 'autonomy.evidence_review']);
    expect(group?.advanced.map((item) => item.subgroup)).toEqual(['Voltas', 'Aval']);
    expect(group?.advanced[0]?.keys.map((key) => key.chave)).toEqual(['loops.limits.portao-repetido', 'loops.brake_multiplier']);
    expect(group?.advancedCount).toBe(3);
    expect(group?.summary).toBe('Aval, push, release');
  });

  it('a âncora de uma chave avançada pede o Avançado aberto', () => {
    expect(anchorOf(SETTINGS_FIXTURE, '#loops.limits.portao-repetido')).toEqual({
      chave: 'loops.limits.portao-repetido',
      categoria: 'Condução',
      anchor: 'conducao',
      advanced: true,
    });
  });

  it('a âncora de uma chave essencial, a da categoria e a do arquivo não pedem o Avançado', () => {
    expect(anchorOf(SETTINGS_FIXTURE, '#main.panel_port')?.advanced).toBe(false);
    expect(anchorOf(SETTINGS_FIXTURE, '#conducao')?.advanced).toBe(false);
    const file = anchorOf(SETTINGS_FIXTURE, '#autonomy');
    expect(file?.advanced).toBe(false);
    expect(file?.categoria).toBe('Condução');
  });

  it('#main.panel_port abre Painel e projeto', () => {
    expect(anchorOf(SETTINGS_FIXTURE, '#main.panel_port')).toEqual({ chave: 'main.panel_port', categoria: 'Painel e projeto', anchor: 'painel', advanced: false });
  });

  it('a chave sem subgrupo vai para Outros', () => {
    const data = { ...SETTINGS_FIXTURE, chaves: SETTINGS_FIXTURE.chaves.map((key) => (key.chave === 'sequences.specs' ? { ...key, subgrupo: null } : key)) };
    expect(groupsOf(data).find((item) => item.name === 'Painel e projeto')?.advanced.map((item) => item.subgroup)).toEqual(['Harness', 'Outros']);
  });
});
