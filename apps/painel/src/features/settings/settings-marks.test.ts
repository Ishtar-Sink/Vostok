import { describe, expect, it } from 'vitest';
import { categoryMarks } from './settings-marks';
import { SETTINGS_FIXTURE } from './settings-fixture';

describe('categoryMarks', () => {
  it('marca a categoria da chave mudada, mesmo no Avançado', () => {
    const marks = categoryMarks(SETTINGS_FIXTURE, ['loops.limits.portao-repetido'], []);
    expect(marks['Condução']).toEqual({ changed: true, error: false });
    expect(marks['Painel e projeto']).toEqual({ changed: false, error: false });
    expect(Object.keys(marks)).toHaveLength(SETTINGS_FIXTURE.categorias.length);
  });

  it('marca a mudança e o erro por categoria', () => {
    const marks = categoryMarks(SETTINGS_FIXTURE, ['main.panel_port'], ['autonomy.max_decisions']);
    expect(marks['Painel e projeto']).toEqual({ changed: true, error: false });
    expect(marks['Condução']).toEqual({ changed: false, error: true });
    expect(marks['Revisões']).toEqual({ changed: false, error: false });
  });
});
