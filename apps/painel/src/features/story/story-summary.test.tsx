import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import type { SpecDetail } from '../../shared/api';
import type { StoryDetail } from '../../shared/story-api';
import { HELD, READY, specDetail, storyTask } from './story-page-fixture';
import { StorySummaryTab } from './story-summary';

afterEach(cleanup);

const MARKDOWN = `## Requisitos funcionais

| ID | Requisito |
|---|---|
| RF-01 | O relatório deve sair em \`planilha\`. |
| RF-02 | A planilha deve ser baixada. |
| RF-03 | O relatório deve ir por fax. |
| RF-09 | Requisito de outra história. |

## Casos de borda

| ID | Situação | Comportamento esperado |
|---|---|---|
| CB-01 | Relatório vazio | Baixa só o cabeçalho |

## Casos de teste

| ID | Caso | Passos |
|---|---|---|
| CT-01 | Baixar a planilha | Abrir e exportar |
`;
const TASKS = [
  storyTask('TASK-01', 'Montar a planilha', { covers: ['CB-01', 'RF-01', 'CT-01'], executed: 'A planilha sai com os **totais**.', problems: 'O mês vazio quebrava.' }),
  storyTask('TASK-02', 'Baixar a planilha', { status: 'in_progress', covers: ['RF-02', 'RF-01', 'RF-77'] }),
  storyTask('TASK-03', 'Mandar por fax', { status: 'cancelled', cancel_reason: 'ninguém usa mais', covers: ['RF-03'] }),
];
const STORY: StoryDetail = { ...READY, tasks: TASKS };

function open(story: StoryDetail = STORY, over: Partial<SpecDetail> = {}) {
  const detail = specDetail([story, HELD], { markdown: MARKDOWN, ...over });
  detail.tasks = detail.tasks.map((task) => (task.id === 'TASK-02' ? { ...task, description: 'Põe o botão na tela.', subtasks: { done: 1, total: 3 } } : task));
  render(<StorySummaryTab detail={detail} story={story} />);
}
const section = (name: string) => within(screen.getByRole('region', { name }));
const row = (name: string, text: string) => within(section(name).getByText(text).closest('li') as HTMLElement);

describe('resumo da história', () => {
  it('o resumo conta as provas e diz o que a história libera', () => {
    open();
    const facts = section('Dados da história');
    expect(facts.getByText('1 aceita, 1 aprovada pela máquina, ainda não olhada')).toBeTruthy();
    expect(facts.getByText('Libera')).toBeTruthy();
    expect(facts.getByRole('link', { name: 'STO-02' }).getAttribute('href')).toBe('/historias/SPEC-001/STO-02');
  });

  it('cada tarefa mostra o que foi executado e os problemas', () => {
    open();
    const task = row('O que a história entrega', 'TASK-01 · Montar a planilha');
    expect(task.getByText('O que foi executado')).toBeTruthy();
    expect(task.getByText('totais').tagName).toBe('STRONG');
    expect(task.getByText('Problemas encontrados')).toBeTruthy();
    expect(task.getByText('O mês vazio quebrava.')).toBeTruthy();
  });

  it('a tarefa aberta mostra a descrição e as subtarefas prontas', () => {
    open();
    const task = row('O que a história entrega', 'TASK-02 · Baixar a planilha');
    expect(task.getByText('Põe o botão na tela.')).toBeTruthy();
    expect(task.getByText('1 de 3 subtarefas prontas')).toBeTruthy();
    expect(task.queryByText('O que foi executado')).toBeNull();
  });

  it('a tarefa cancelada diz por que não foi entregue', () => {
    open();
    expect(row('O que a história entrega', 'TASK-03 · Mandar por fax').getByText('Não entregue: ninguém usa mais')).toBeTruthy();
  });

  it('os requisitos trazem o texto da spec, as tarefas e o estado', () => {
    open();
    const list = section('Requisitos atendidos').getByRole('list', { name: 'Requisitos da história' });
    const rows = Array.from(list.children).map((item) => item.textContent);
    expect(rows).toEqual([
      'RF-01O relatório deve sair em planilha.em abertoTASK-01, TASK-02',
      'RF-02A planilha deve ser baixada.em abertoTASK-02',
      'RF-03O relatório deve ir por fax.não entregueTASK-03',
      'CB-01Relatório vazio: Baixa só o cabeçalhoentregueTASK-01',
      'RF-77Sem texto na spec.em abertoTASK-02',
    ]);
  });

  it('o teste do critério traz o nome do caso', () => {
    open();
    expect(row('Critérios e evidências', 'CT-01').getByText('Baixar a planilha')).toBeTruthy();
    expect(row('Critérios e evidências', 'CT-02').getByText('sem evidência')).toBeTruthy();
  });

  it('sem requisito coberto a seção não aparece', () => {
    open({ ...STORY, tasks: [storyTask('TASK-01', 'Montar a planilha', { covers: ['CT-01'] })] });
    expect(screen.queryByRole('region', { name: 'Requisitos atendidos' })).toBeNull();
    expect(screen.getByRole('region', { name: 'O que a história entrega' })).toBeTruthy();
  });
});
