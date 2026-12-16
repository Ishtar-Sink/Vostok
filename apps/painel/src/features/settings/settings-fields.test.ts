import { describe, expect, it } from 'vitest';
import { anchorOf, groupsOf } from './settings-fields';
import { SETTINGS_FIXTURE } from './settings-fixture';

describe('settingsFields', () => {
  it('agrupa as chaves na ordem das categorias da API', () => {
    const groups = groupsOf(SETTINGS_FIXTURE);
    expect(groups.map((group) => group.name)).toEqual(['Agentes e modelos', 'Revisões', 'Condução', 'Execução', 'Documentos finais', 'Memória e contexto', 'Pastas e formato']);
    for (const group of groups) {
      expect(group.keys.every((key) => key.categoria === group.name)).toBe(true);
      expect(group.anchor).toBe(SETTINGS_FIXTURE.categorias.find((item) => item.nome === group.name)?.ancora);
    }
    expect(groups.find((group) => group.name === 'Documentos finais')?.keys.map((key) => key.rotulo)).toEqual([
      'Tamanho máximo para embutir',
      'Nome da marca',
      'Cor principal da marca',
      'Fonte dos títulos',
    ]);
    expect(groups.find((group) => group.name === 'Pastas e formato')?.keys.map((key) => key.chave)).toEqual([
      'tasks.change_subsection',
      'specs.front_matter',
      'tasks.extra_do_usuario',
    ]);
  });

  it('acha a chave e a categoria da âncora', () => {
    expect(anchorOf(SETTINGS_FIXTURE, '#autonomy.max_decisions')).toEqual({ chave: 'autonomy.max_decisions', categoria: 'Condução', anchor: 'conducao' });
    expect(anchorOf(SETTINGS_FIXTURE, '#tasks')).toEqual({ chave: null, categoria: 'Pastas e formato', anchor: 'formato' });
    expect(anchorOf(SETTINGS_FIXTURE, '#documentos')).toEqual({ chave: null, categoria: 'Documentos finais', anchor: 'documentos' });
    expect(anchorOf(SETTINGS_FIXTURE, '#documents.brand.name')).toEqual({ chave: 'documents.brand.name', categoria: 'Documentos finais', anchor: 'documentos' });
    expect(anchorOf(SETTINGS_FIXTURE, '#context')).toBeNull();
    expect(anchorOf(SETTINGS_FIXTURE, '#nada')).toBeNull();
    expect(anchorOf(SETTINGS_FIXTURE, '')).toBeNull();
  });
});
