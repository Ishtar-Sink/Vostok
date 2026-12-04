import { describe, expect, it } from 'vitest';
import type { CatalogSetting } from '../../shared/api';
import { changedValues, filesFor, localErrors, shownValue, structuralChanges } from './settings-draft';
import { SETTINGS_FIXTURE } from './settings-fixture';

const keyOf = (chave: string) => SETTINGS_FIXTURE.chaves.find((key) => key.chave === chave) as CatalogSetting;

describe('settingsDraft', () => {
  it('mostra o valor do rascunho ou o lido', () => {
    expect(shownValue(keyOf('autonomy.max_decisions'), {})).toBe(0);
    expect(shownValue(keyOf('autonomy.max_decisions'), { 'autonomy.max_decisions': 7 })).toBe(7);
  });

  it('lista só as chaves com valor diferente do lido', () => {
    const draft = {
      'autonomy.max_decisions': 0,
      'tasks.regression_alert': ['FAILED', 'error'],
      'main.review.task': false,
      'memory.search_max_results': 9,
    };
    expect(changedValues(SETTINGS_FIXTURE, draft)).toEqual({ 'main.review.task': false, 'memory.search_max_results': 9 });
    expect(changedValues(SETTINGS_FIXTURE, { 'tasks.regression_alert': ['error', 'FAILED'] })).toEqual({
      'tasks.regression_alert': ['error', 'FAILED'],
    });
  });

  it('compara listas pelo conteúdo', () => {
    const data = {
      ...SETTINGS_FIXTURE,
      chaves: SETTINGS_FIXTURE.chaves.map((key) => (key.chave === 'tasks.regression_alert' ? { ...key, valor: ['a', 'b'] } : key)),
    };
    expect(changedValues(data, { 'tasks.regression_alert': ['a', 'b'] })).toEqual({});
    expect(changedValues(data, { 'tasks.regression_alert': ['b', 'a'] })).toEqual({ 'tasks.regression_alert': ['b', 'a'] });
  });

  it('lista as estruturais mudadas com o aviso', () => {
    const draft = { 'tasks.change_subsection': 'Alterar', 'autonomy.max_decisions': 3 };
    const changes = structuralChanges(SETTINGS_FIXTURE, draft);
    expect(changes.map((key) => key.chave)).toEqual(['tasks.change_subsection']);
    expect(changes[0].aviso).toBe('Mudar isto quebra as tarefas existentes.');
    expect(structuralChanges(SETTINGS_FIXTURE, { 'tasks.change_subsection': 'Mudar' })).toEqual([]);
  });

  it('envia o sha256 só dos arquivos das chaves mudadas', () => {
    expect(filesFor(SETTINGS_FIXTURE, ['autonomy.max_decisions', 'autonomy.evidence_review', 'memory.search_max_results'])).toEqual({
      'autonomy.yml': SETTINGS_FIXTURE.arquivos['autonomy.yml'],
      'memory.yml': SETTINGS_FIXTURE.arquivos['memory.yml'],
    });
    expect(filesFor(SETTINGS_FIXTURE, [])).toEqual({});
  });

  it('recusa número que não é inteiro sem chamar a gravação', () => {
    expect(localErrors(SETTINGS_FIXTURE, { 'autonomy.max_decisions': '' })).toEqual({ 'autonomy.max_decisions': 'Informe um número inteiro.' });
    expect(localErrors(SETTINGS_FIXTURE, { 'autonomy.max_decisions': 2.5 })).toEqual({ 'autonomy.max_decisions': 'Informe um número inteiro.' });
    expect(localErrors(SETTINGS_FIXTURE, { 'autonomy.max_decisions': 4, 'tasks.change_subsection': '' })).toEqual({});
  });

  it('descartar volta aos valores lidos', () => {
    expect(changedValues(SETTINGS_FIXTURE, {})).toEqual({});
    expect(localErrors(SETTINGS_FIXTURE, {})).toEqual({});
    expect(shownValue(keyOf('tasks.change_subsection'), {})).toBe('Mudar');
  });
});
