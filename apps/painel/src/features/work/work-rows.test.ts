import { describe, expect, it } from 'vitest';
import type { Overview } from '../../shared/api';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { overview, projects, task } from './work-fixture';
import { MAX_ROWS, buildWork, progressText, sortRows, stateCounts, type WorkRow } from './work-rows';

const ids = (rows: { id: string }[]) => rows.map((row) => row.id);
const params = (over: Partial<WorkParams> = {}): WorkParams => ({ ...DEFAULT_WORK_PARAMS, ...over });
const work = (over?: Partial<WorkParams>) => buildWork(projects, overview, params(over));

describe('buildWork', () => {
  const archivedOverview: Overview = { ...overview, archived: [{ ...overview.archived[0], tasks: [task('TASK-01', 'done'), task('TASK-02', 'done'), task('TASK-03', 'done')] }, overview.archived[1]] };
  const archivedWork = (over?: Partial<WorkParams>) => buildWork(projects, archivedOverview, params(over));

  it('Em andamento é o padrão e deixa de fora rascunhos e arquivadas', () => {
    expect(ids(work().list)).toEqual(['SPEC-001']);
    expect(ids(work().roots)).toEqual(['PRJ-001']);
    expect([work().specs, work().tasks]).toEqual([1, 3]);
  });

  it('Rascunhos traz só as specs em rascunho', () => {
    const rascunhos = work({ state: 'rascunhos' });
    expect(ids(rascunhos.list)).toEqual(['SPEC-004']);
    expect(ids(rascunhos.roots)).toEqual(['sem-projeto']);
    expect(ids(rascunhos.childrenOf('sem-projeto'))).toEqual(['SPEC-004']);
    expect(rascunhos.tasks).toBe(0);
  });

  it('Arquivadas traz as specs arquivadas e as canceladas', () => {
    const arquivadas = work({ state: 'arquivadas' });
    expect(ids(arquivadas.list)).toEqual(['SPEC-009', 'SPEC-010']);
    expect(ids(arquivadas.roots)).toEqual(['PRJ-001', 'sem-projeto']);
    expect(ids(arquivadas.childrenOf('sem-projeto'))).toEqual(['SPEC-010']);
  });

  it('Todas traz as quatro specs', () => {
    expect([work({ state: 'todas' }).specs, work({ state: 'todas' }).tasks]).toEqual([4, 3]);
  });

  it('no nível Tarefas a lista tem uma linha por tarefa, com a spec como pai', () => {
    const rows = work({ level: 'tarefas' }).list;
    expect(ids(rows)).toEqual(['TASK-01', 'TASK-02', 'TASK-03']);
    expect(rows.map((row) => row.parent)).toEqual(['SPEC-001', 'SPEC-001', 'SPEC-001']);
    expect(rows.map((row) => row.depth)).toEqual([0, 0, 0]);
  });

  it('a árvore tem projeto, spec e tarefa', () => {
    expect(ids(work().childrenOf('PRJ-001'))).toEqual(['SPEC-001']);
    expect(ids(work().childrenOf('SPEC-001'))).toEqual(['TASK-01', 'TASK-02', 'TASK-03']);
  });

  it('o progresso é de tarefas concluídas', () => {
    const spec = work().childrenOf('PRJ-001')[0];
    expect([spec.done, spec.total]).toEqual([1, 3]);
    expect(spec.href).toBe('/specs/SPEC-001');
    expect(work().childrenOf('SPEC-001')[0].href).toBe('/tarefas/SPEC-001/TASK-01');
  });

  it('Com pendência deixa só o que espera o usuário', () => {
    const pendentes = work({ pending: true });
    expect([pendentes.specs, pendentes.tasks]).toEqual([1, 1]);
    expect(ids(work({ level: 'tarefas', pending: true }).list)).toEqual(['TASK-03']);
    expect(work({ pending: true, state: 'rascunhos' }).specs).toBe(0);
  });

  it('a busca acha por ID ou título, sem diferenciar acento, em todos os estados', () => {
    expect(ids(work({ search: 'spec-009' }).list)).toEqual(['SPEC-009']);
    const porSpec = work({ search: 'titulo spec-001' });
    expect([porSpec.specs, porSpec.tasks]).toEqual([1, 3]);
    const porTarefa = work({ search: 'task-02' });
    expect([porTarefa.specs, porTarefa.tasks]).toEqual([1, 1]);
    expect(work({ search: 'nada' }).specs).toBe(0);
  });

  it('a busca por spec traz as tarefas dela no nível Tarefas', () => {
    expect(ids(work({ level: 'tarefas', search: 'SPEC-001' }).list)).toEqual(['TASK-01', 'TASK-02', 'TASK-03']);
  });

  it('o detalhe da spec e o da tarefa dizem o que cada um tem', () => {
    expect(work().childrenOf('PRJ-001')[0].detail[0]).toBe('Recurso');
    expect(work().childrenOf('SPEC-001')[0].detail).toEqual(['onda 1']);
    expect(work().childrenOf('SPEC-001')[1].detail).toEqual([]);
    expect(work().roots[0].detail).toEqual(['2 specs', '1 rascunho']);
  });

  it('aceita a resposta de um recurso só', () => {
    expect(ids(buildWork(projects, { project: 'x' } as Overview, params()).roots)).toEqual(['PRJ-001']);
    expect(ids(buildWork(undefined, overview, params()).roots)).toEqual(['sem-projeto']);
    expect(buildWork(undefined, {} as Overview, params({ state: 'todas' })).list).toEqual([]);
  });

  it('a linha traz pendência, onda e persona', () => {
    const rows = work({ level: 'tarefas' }).list;
    expect(rows.map((row) => row.wave)).toEqual(['1', '', '1']);
    expect(rows.map((row) => row.persona)).toEqual(['dev', 'qa', 'arq']);
    expect(rows[2].pendency).toBe('1 bloqueada');
    expect(rows[0].pendency).toBe('');
  });

  it('Arquivadas traz as tarefas da spec arquivada e marca as linhas', () => {
    const rows = archivedWork({ state: 'arquivadas', level: 'tarefas' }).list;
    expect(ids(rows)).toEqual(['TASK-01', 'TASK-02', 'TASK-03']);
    expect(rows.every((row) => row.archived === true)).toBe(true);
    expect(rows.map((row) => row.parent)).toEqual(['SPEC-009', 'SPEC-009', 'SPEC-009']);
    expect(archivedWork({ state: 'arquivadas' }).list.map((row) => row.archived)).toEqual([true, true]);
    expect(archivedWork({ state: 'arquivadas' }).tasks).toBe(3);
  });

  it('a spec arquivada com tarefas abre na árvore', () => {
    expect(ids(archivedWork({ state: 'arquivadas' }).childrenOf('SPEC-009'))).toEqual(['TASK-01', 'TASK-02', 'TASK-03']);
  });

  it('a busca acha a tarefa arquivada a partir de qualquer estado', () => {
    const rows = archivedWork({ level: 'tarefas', search: 'TASK-02' }).list;
    expect(ids(rows)).toEqual(['TASK-02', 'TASK-02']);
    expect(rows.map((row) => row.parent)).toEqual(['SPEC-001', 'SPEC-009']);
    expect(rows.map((row) => row.archived)).toEqual([false, true]);
  });

  it('Em andamento não traz arquivadas com tarefas', () => {
    expect(ids(archivedWork().list)).toEqual(['SPEC-001']);
  });

  it('o limite da tabela é de 300 linhas', () => {
    expect(MAX_ROWS).toBe(300);
  });
});

describe('grupo Specs sem projeto', () => {
  const todas = work({ state: 'todas' });

  it('vem depois dos projetos, com as specs sem projeto dentro e o número delas no total', () => {
    expect(ids(todas.roots)).toEqual(['PRJ-001', 'sem-projeto']);
    const group = todas.roots[1];
    expect([group.title, group.group, group.total, group.depth, group.hasChildren]).toEqual(['Specs sem projeto', true, 2, 0, true]);
    expect([group.status, group.pendency, group.href]).toEqual(['', '', '']);
    expect(ids(todas.childrenOf('sem-projeto'))).toEqual(['SPEC-004', 'SPEC-010']);
    expect(todas.childrenOf('sem-projeto').map((row) => row.depth)).toEqual([1, 1]);
  });

  it('some quando nenhuma spec sem projeto passa pelos filtros', () => {
    expect(ids(work().roots)).toEqual(['PRJ-001']);
    expect(ids(work({ search: 'SPEC-001' }).roots)).toEqual(['PRJ-001']);
  });

  it('não entra na Lista nem na contagem', () => {
    expect(ids(todas.list)).toEqual(['SPEC-001', 'SPEC-004', 'SPEC-009', 'SPEC-010']);
    expect(todas.specs).toBe(4);
  });
});

describe('progressText', () => {
  const rowOf = (over: Partial<WorkRow>) => ({ ...work().roots[0], ...over });

  it('escreve "N de M tarefas" na spec e "N de M specs" no projeto, no singular com um só', () => {
    expect(progressText(rowOf({ level: 'spec', done: 0, total: 7 }))).toBe('0 de 7 tarefas');
    expect(progressText(rowOf({ level: 'project', done: 1, total: 2 }))).toBe('1 de 2 specs');
    expect(progressText(rowOf({ level: 'project', done: 0, total: 1 }))).toBe('0 de 1 spec');
    expect(progressText(rowOf({ level: 'project', done: 0, total: 0 }))).toBe('sem specs');
    expect(progressText(rowOf({ level: 'spec', done: 0, total: 1 }))).toBe('0 de 1 tarefa');
  });

  it('escreve "sem tarefas" quando o total é zero e "N specs" no grupo', () => {
    expect(progressText(rowOf({ level: 'spec', done: 0, total: 0 }))).toBe('sem tarefas');
    expect(progressText(rowOf({ group: true, total: 12 }))).toBe('12 specs');
    expect(progressText(rowOf({ group: true, total: 1 }))).toBe('1 spec');
  });

  it('não escreve nada na tarefa, que nunca mostra "1 de 1 tarefas"', () => {
    expect(progressText(rowOf({ level: 'task', done: 1, total: 1 }))).toBe('');
    expect(progressText(rowOf({ level: 'task', done: 0, total: 1 }))).toBe('');
  });
});

describe('ação e cor da linha', () => {
  it('a linha de tarefa traz a ação e a de spec traz a cor da pendência', () => {
    const rows = work({ level: 'tarefas' }).list;
    expect(rows.map((row) => row.action?.text)).toEqual(['—', '—', 'Destravar']);
    expect(rows[2].action).toEqual({ kind: 'unblock', count: 0, text: 'Destravar', cardText: 'Destravar', tone: 'danger' });
    expect(work().list[0].pendencyTone).toBe('danger');
    expect(work().list[0].action).toBeUndefined();
    expect(rows[0].pendencyTone).toBeUndefined();
  });
});

describe('sortRows', () => {
  const rows = work({ level: 'tarefas' }).list;

  it('sem ordem mantém a lista', () => {
    expect(sortRows(rows, null)).toBe(rows);
  });

  it('a onda ordena como número e deixa a sem onda por último', () => {
    expect(ids(sortRows(rows, { key: 'wave', direction: 'ascending' }))).toEqual(['TASK-01', 'TASK-03', 'TASK-02']);
    expect(ids(sortRows(rows, { key: 'wave', direction: 'descending' }))).toEqual(['TASK-01', 'TASK-03', 'TASK-02']);
  });

  it('a persona ordena em ordem alfabética', () => {
    expect(ids(sortRows(rows, { key: 'persona', direction: 'ascending' }))).toEqual(['TASK-03', 'TASK-01', 'TASK-02']);
    expect(ids(sortRows(rows, { key: 'persona', direction: 'descending' }))).toEqual(['TASK-02', 'TASK-01', 'TASK-03']);
  });
});

describe('stateCounts', () => {
  it('conta as specs de cada estado', () => {
    expect(stateCounts(overview)).toEqual({ andamento: 1, rascunhos: 1, arquivadas: 2, todas: 4 });
    expect(stateCounts({})).toEqual({ andamento: 0, rascunhos: 0, arquivadas: 0, todas: 0 });
  });
});
