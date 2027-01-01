import { describe, expect, it } from 'vitest';
import { lineageItems } from '../layout/lineage';
import { parseRoute } from './router';

describe('endereço da tarefa avulsa', () => {
  it('lê a rota da avulsa', () => {
    expect(parseRoute('/tarefas/QT-001')).toEqual({ page: 'task', spec: null, task: 'QT-001' });
    expect(parseRoute('/tarefas/QT-001', '?aba=mudancas')).toEqual({ page: 'task', spec: null, task: 'QT-001', tab: 'mudancas' });
  });

  it('lê a rota da subtarefa da avulsa', () => {
    expect(parseRoute('/tarefas/QT-001/SUB-01')).toEqual({ page: 'subtask', spec: null, task: 'QT-001', subtask: 'SUB-01' });
    expect(parseRoute('/tarefas/QT-001/SUB-01/x')).toEqual({ page: 'missing' });
  });

  it('monta a trilha sem spec', () => {
    const items = lineageItems(parseRoute('/tarefas/QT-001'), []);
    expect(items.map((item) => item.label)).toEqual(['Início', 'Trabalho', 'QT-001']);
  });
});
