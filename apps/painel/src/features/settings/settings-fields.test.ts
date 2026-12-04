import { describe, expect, it } from 'vitest';
import { anchorOf, groupsOf } from './settings-fields';
import { SETTINGS_FIXTURE } from './settings-fixture';

describe('settingsFields', () => {
  it('agrupa as chaves na ordem dos grupos da API', () => {
    const groups = groupsOf(SETTINGS_FIXTURE);
    expect(groups.map((group) => group.name)).toEqual(['Autonomia', 'Revisões', 'Tarefas', 'Documentos', 'Tema', 'Specs', 'Modelos', 'Memória']);
    for (const group of groups) {
      expect(group.keys.every((key) => key.grupo === group.name)).toBe(true);
      expect(group.anchor).toBe(SETTINGS_FIXTURE.grupos?.find((item) => item.nome === group.name)?.ancora);
    }
    expect(groups.find((group) => group.name === 'Tema')?.keys.map((key) => key.rotulo)).toEqual([
      'Nome da marca',
      'Cor principal da marca',
      'Fonte dos títulos',
    ]);
    expect(groups.find((group) => group.name === 'Documentos')?.keys.map((key) => key.rotulo)).toEqual(['Tamanho máximo para embutir']);
    expect(groups.find((group) => group.name === 'Tarefas')?.keys.map((key) => key.chave)).toEqual([
      'tasks.regression_alert',
      'tasks.change_subsection',
      'tasks.extra_do_usuario',
    ]);
  });

  it('acha a chave e o grupo da âncora', () => {
    expect(anchorOf(SETTINGS_FIXTURE, '#autonomy.max_decisions')).toEqual({ chave: 'autonomy.max_decisions', grupo: 'Autonomia', anchor: 'autonomy' });
    expect(anchorOf(SETTINGS_FIXTURE, '#tasks')).toEqual({ chave: null, grupo: 'Tarefas', anchor: 'tasks' });
    expect(anchorOf(SETTINGS_FIXTURE, '#tema')).toEqual({ chave: null, grupo: 'Tema', anchor: 'tema' });
    expect(anchorOf(SETTINGS_FIXTURE, '#documents.brand.name')).toEqual({ chave: 'documents.brand.name', grupo: 'Tema', anchor: 'tema' });
    expect(anchorOf(SETTINGS_FIXTURE, '#context')).toBeNull();
    expect(anchorOf(SETTINGS_FIXTURE, '#nada')).toBeNull();
    expect(anchorOf(SETTINGS_FIXTURE, '')).toBeNull();
  });
});
