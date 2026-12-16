import { describe, expect, it } from 'vitest';
import { SETTINGS_FIXTURE } from './settings-fixture';
import { changeSummary } from './settings-summary';

describe('changeSummary', () => {
  it('conta as mudanças e lista as categorias na ordem da API', () => {
    const summary = changeSummary(SETTINGS_FIXTURE, { 'memory.search_max_results': 9, 'autonomy.max_decisions': 3 });
    expect(summary).toEqual({ count: 2, categories: ['Condução', 'Memória e contexto'], structural: 0 });
  });

  it('conta as chaves estruturais mudadas', () => {
    const summary = changeSummary(SETTINGS_FIXTURE, { 'tasks.change_subsection': 'Outra' });
    expect(summary).toEqual({ count: 1, categories: ['Pastas e formato'], structural: 1 });
  });

  it('um valor igual ao lido não conta como mudança', () => {
    expect(changeSummary(SETTINGS_FIXTURE, { 'autonomy.max_decisions': 0 })).toEqual({ count: 0, categories: [], structural: 0 });
  });
});
