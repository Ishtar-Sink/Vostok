import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import type { TaskSummary } from '../../shared/api';
import { statusLabel } from '../../shared/status';
import { NO_TASKS, SpecTasks } from './spec-tasks';
import css from './spec-tasks.module.css?raw';

const counts = (a_conferir: number) => ({ a_conferir, nao_geradas: 0, recusadas: 0, conferidas: 0 });
const task = (id: string, status: string, wave: string, extra: Partial<TaskSummary> = {}): TaskSummary => ({ id, title: `Título ${id}`, status, wave, profile: 'padrao', persona: 'dev', model: '', depends_on: '', covers: '', type: 'tarefa', description: '', ...extra });

const TASKS = [
  task('TASK-01', 'done', '1'),
  task('TASK-02', 'done', '1'),
  task('TASK-03', 'cancelled', '2'),
  task('TASK-04', 'done', '2'),
  task('TASK-05', 'blocked', '3'),
  task('TASK-06', 'awaiting_review', '3', { evidence_counts: counts(2), persona: 'ui-ux-designer' }),
  task('TASK-07', 'awaiting_review', '3', { evidence_counts: counts(0) }),
  task('TASK-08', 'pending', '3'),
  task('TASK-09', 'executed', '3'),
  task('TASK-10', 'approved', '3'),
  task('TASK-11', 'queued', '3'),
  task('TASK-12', 'in_progress', '3'),
  task('TASK-13', 'validating', '3'),
  task('TASK-14', 'done', '3'),
];

const rowOf = (id: string) => screen.getByText(id).closest('tr') as HTMLElement;
const cellOf = (id: string, label: string) => rowOf(id).querySelector(`td[data-label="${label}"]`) as HTMLElement;
const wave = (name: string | RegExp) => screen.getByRole('button', { name });

afterEach(() => {
  cleanup();
  history.replaceState(null, '', '/');
});

describe('SpecTasks', () => {
  it('a onda concluída e a com cancelada começam recolhidas e a em andamento aberta', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    expect(screen.getAllByRole('table')).toHaveLength(1);
    expect(screen.getByRole('table', { name: 'Tarefas da spec' })).toBeTruthy();
    expect(wave('Onda 1 · 2 de 2 concluídas').getAttribute('aria-expanded')).toBe('false');
    expect(wave('Onda 2 · 2 de 2 concluídas').getAttribute('aria-expanded')).toBe('false');
    expect(wave('Onda 3 · 1 de 10 concluídas').getAttribute('aria-expanded')).toBe('true');
    expect(screen.queryByText('TASK-01')).toBeNull();
    expect(screen.queryByText('TASK-03')).toBeNull();
    expect(screen.getByText('TASK-05')).toBeTruthy();
    expect(screen.getByText('TASK-14')).toBeTruthy();
  });

  it('cada onda é uma linha da mesma tabela, com a seta e a contagem de concluídas', () => {
    const { container } = render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    const heads = Array.from(container.querySelectorAll('tr[data-group]'));
    expect(heads.map((head) => head.textContent)).toEqual(['Onda 12 de 2 concluídas', 'Onda 22 de 2 concluídas', 'Onda 31 de 10 concluídas']);
    for (const head of heads) expect(head.querySelector('button svg')).toBeTruthy();
    expect(within(screen.getByRole('table', { name: 'Tarefas da spec' })).getAllByRole('row')).toHaveLength(1 + 3 + 10);
  });

  it('o clique no cabeçalho alterna a onda', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    fireEvent.click(wave(/^Onda 1 /));
    expect(screen.getByText('TASK-02')).toBeTruthy();
    fireEvent.click(wave(/^Onda 1 /));
    expect(screen.queryByText('TASK-02')).toBeNull();
    fireEvent.click(wave(/^Onda 3 /));
    expect(screen.queryByText('TASK-05')).toBeNull();
    fireEvent.click(wave(/^Onda 3 /));
    expect(screen.getByText('TASK-05')).toBeTruthy();
  });

  it('as colunas são Tarefa, Status, Progresso e Pendência, mais a seta com cabeçalho só para leitor de tela', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    const table = screen.getByRole('table', { name: 'Tarefas da spec' });
    expect(within(table).getAllByRole('columnheader').map((header) => header.textContent)).toEqual(['Tarefa', 'Status', 'Progresso', 'Pendência', 'Abrir']);
  });

  it('a linha da tarefa mostra o selo do nível, o ID, o título com a persona abaixo, onda N e a seta', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    const row = rowOf('TASK-06');
    expect((row.querySelector('td') as HTMLElement).textContent).toBe('TarefaTASK-06Título TASK-06ui-ux-designer');
    expect(cellOf('TASK-06', 'Progresso').textContent).toBe('onda 3');
    const arrow = within(row).getByRole('link', { name: 'Abrir TASK-06' });
    expect(arrow.getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-06');
    expect(arrow.getAttribute('title')).toBe('Abrir TASK-06');
    expect(arrow.textContent).toBe('');
    expect(within(row).queryByText('Abrir')).toBeNull();
  });

  it('o selo de status de cada tarefa é o de hoje', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    for (const item of TASKS.filter((entry) => entry.wave === '3')) {
      expect(within(cellOf(item.id, 'Status')).getByText(statusLabel(item.status))).toBeTruthy();
    }
  });

  it('a pendência da tarefa escreve a ação da tabela, com a cor de cada uma', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    const expected: [string, string, RegExp][] = [
      ['TASK-05', 'Destravar', /danger/],
      ['TASK-06', 'Conferir 2 evidências', /primary/],
      ['TASK-07', 'aguarda o agente', /muted/],
      ['TASK-08', 'Aprovar tarefa', /primary/],
      ['TASK-09', 'Finalizar tarefa', /primary/],
      ['TASK-10', '—', /muted/],
      ['TASK-11', '—', /muted/],
      ['TASK-12', '—', /muted/],
      ['TASK-13', '—', /muted/],
      ['TASK-14', '—', /muted/],
    ];
    for (const [id, text, tone] of expected) {
      expect(within(cellOf(id, 'Pendência')).getByText(text).className).toMatch(tone);
    }
  });

  it('a onda sem número vem por último, com Sem onda e um traço em Progresso', () => {
    const { container } = render(<SpecTasks spec="SPEC-001" tasks={[task('TASK-01', 'pending', ''), task('TASK-02', 'pending', '1')]} />);
    expect(Array.from(container.querySelectorAll('tr[data-group]')).map((head) => head.textContent)).toEqual(['Onda 10 de 1 concluídas', 'Sem onda0 de 1 concluídas']);
    expect(cellOf('TASK-01', 'Progresso').textContent).toBe('—');
    expect(cellOf('TASK-02', 'Progresso').textContent).toBe('onda 1');
  });

  it('a linha leva à página da tarefa', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    fireEvent.click(screen.getByText('Título TASK-12'));
    expect(window.location.pathname).toBe('/tarefas/SPEC-001/TASK-12');
  });

  it('spec sem tarefas mostra o aviso', () => {
    render(<SpecTasks spec="SPEC-001" tasks={[]} />);
    expect(screen.getByText('Sem tarefas. Criadas na aprovação do plano.')).toBeTruthy();
    expect(NO_TASKS).toBe('Sem tarefas. Criadas na aprovação do plano.');
    expect(screen.queryByRole('table')).toBeNull();
  });

  it('na spec arquivada cada tarefa leva o selo Arquivada', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} archived />);
    expect(within(screen.getByRole('table', { name: 'Tarefas da spec' })).getAllByText('Arquivada')).toHaveLength(10);
    cleanup();
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    expect(screen.queryByText('Arquivada')).toBeNull();
  });

  it('o cabeçalho da onda tem o texto em caixa alta, a contagem à direita e o foco com contorno', () => {
    expect(css).toMatch(/button\.waveToggle \{[^}]*text-transform: uppercase;/);
    expect(css).toMatch(/button\.waveToggle:hover:not\(:disabled\) \{ background: var\(--surface-hover\); \}/);
    expect(css).toMatch(/button\.waveToggle:focus-visible \{ outline: 2px solid var\(--accent\); outline-offset: -2px; \}/);
    expect(css).toMatch(/\.waveCount \{[^}]*margin-left: auto;[^}]*text-transform: none;/);
  });

  it('a seta encosta na borda direita e vira área de toque de 44 px no celular', () => {
    expect(css).toMatch(/\.go \{[^}]*position: absolute;[^}]*justify-content: flex-end;[^}]*padding-right: var\(--s4\);/);
    expect(css).toMatch(/\.go:hover \{ background: linear-gradient\(to right, transparent, var\(--primary-soft\)\); color: var\(--primary\); \}/);
    expect(css).toMatch(/@media \(max-width: 720px\) \{[\s\S]*td:has\(> \.go\) \{[^}]*width: 44px;/);
    expect(css).toMatch(/@media \(max-width: 720px\) \{[\s\S]*tr td:not\(\[data-primary\]\):has\(> \.go\)::before \{ content: none; \}/);
  });

  it('as larguras deixam o selo e a pendência numa linha, e o celular segue o cartão do estudo', () => {
    render(<SpecTasks spec="SPEC-001" tasks={TASKS} />);
    const widths = [...document.querySelectorAll('col')].map((col) => col.style.width);
    expect(widths.slice(1)).toEqual(['216px', '92px', '172px', '110px']);
    const mobile = css.slice(css.indexOf('@media (max-width: 720px)'));
    expect(mobile).toMatch(/\.tasksTab tbody tr:not\(\[data-group\]\) \{[^}]*grid-template-columns: max-content minmax\(0, 1fr\);/);
    expect(mobile).toMatch(/\.tasksTab tbody td:nth-child\(2\) > span \{ white-space: nowrap; \}/);
    expect(mobile).toMatch(/\.tasksTab tbody td:nth-child\(4\) \{[^}]*grid-row: 2;[^}]*text-align: right !important;/);
    expect(mobile).toMatch(/\.tasksTab tbody td:has\(> \.noAction\) \{ display: none; \}/);
    expect(cellOf('TASK-12', 'Pendência').firstElementChild?.className).toContain('noAction');
    expect(cellOf('TASK-07', 'Pendência').firstElementChild?.className).not.toContain('noAction');
    expect(mobile).toMatch(/\.tasksTab tbody td:nth-child\(n\)::before \{ content: none; \}/);
  });
});
