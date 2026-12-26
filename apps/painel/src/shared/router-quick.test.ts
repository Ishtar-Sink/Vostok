import { describe, expect, it } from 'vitest';
import { lineageItems } from '../layout/lineage';
import { parseRoute } from './router';

describe('endereço da tarefa avulsa', () => {
  it('lê a rota da avulsa', () => {
    expect(parseRoute('/tarefas/QT-001')).toEqual({ page: 'task', spec: null, task: 'QT-001' });
    expect(parseRoute('/tarefas/QT-001', '?aba=mudancas')).toEqual({ page: 'task', spec: null, task: 'QT-001', tab: 'mudancas' });
  });

  it('monta a trilha sem spec', () => {
    const items = lineageItems(parseRoute('/tarefas/QT-001'), []);
    expect(items.map((item) => item.label)).toEqual(['Início', 'Trabalho', 'QT-001']);
  });
});
