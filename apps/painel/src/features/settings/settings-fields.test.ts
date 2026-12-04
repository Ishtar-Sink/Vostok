import { describe, expect, it } from 'vitest';
import { anchorOf, groupsOf } from './settings-fields';
import { SETTINGS_FIXTURE } from './settings-fixture';

describe('settingsFields', () => {
  it('agrupa as chaves na ordem do catálogo', () => {
    const groups = groupsOf(SETTINGS_FIXTURE);
    expect(groups.map((group) => group.name)).toEqual(['Autonomia', 'Revisões', 'Tarefas', 'Documentos', 'Specs', 'Modelos', 'Memória']);
    for (const group of groups) {
      expect(group.keys.every((key) => key.grupo === group.name)).toBe(true);
      expect(group.anchor).toBe(group.keys[0].arquivo.replace(/\.yml$/, ''));
    }
    expect(groups.find((group) => group.name === 'Tarefas')?.keys.map((key) => key.chave)).toEqual([
      'tasks.regression_alert',
      'tasks.change_subsection',
      'tasks.extra_do_usuario',
    ]);
  });

  it('acha a chave e o grupo da âncora', () => {
    expect(anchorOf(SETTINGS_FIXTURE, '#autonomy.max_decisions')).toEqual({ chave: 'autonomy.max_decisions', grupo: 'Autonomia', anchor: 'autonomy' });
    expect(anchorOf(SETTINGS_FIXTURE, '#tasks')).toEqual({ chave: null, grupo: 'Tarefas', anchor: 'tasks' });
    expect(anchorOf(SETTINGS_FIXTURE, '#nada')).toBeNull();
    expect(anchorOf(SETTINGS_FIXTURE, '')).toBeNull();
  });
});
