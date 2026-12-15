import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { OpenSpec, TaskSummary } from '../../shared/api';
import { blockOf } from '../../theme/css-blocks';
import { ActionIcon } from './home-icons';
import { HomePage } from './home-page';
import css from './home-page.module.css?raw';

const task = (id: string, status: string, over: Partial<TaskSummary> = {}): TaskSummary => ({
  id,
  title: `Título ${id}`,
  status,
  wave: '1',
  profile: 'padrao',
  persona: '',
  model: '',
  depends_on: '',
  covers: '',
  type: 'tarefa',
  description: '',
  ...over,
});

const spec = (id: string, status: string, tasks: TaskSummary[] = []): OpenSpec => ({
  meta: { id, title: `Spec ${id}`, status, type: 'feature', author: '', created_at: '', updated_at: '', refined_at: '', approved_at: '', adjustments: '' },
  plan: false,
  plan_outdated: false,
  tasks,
});

const PENDENCIAS = [
  spec('SPEC-001', 'planned', [
    task('TASK-01', 'blocked', { waiting_reason: 'aguarda o contrato', status_since: '2026-12-05T12:00:00' }),
    task('TASK-02', 'awaiting_review', { pending_reviews: 3 }),
    task('TASK-03', 'in_progress'),
  ]),
  spec('SPEC-002', 'planned', [task('TASK-01', 'executed')]),
];

const TRES_TAREFAS = [spec('SPEC-010', 'planned', [task('TASK-01', 'pending'), task('TASK-02', 'pending'), task('TASK-03', 'pending')])];

async function show(specs: OpenSpec[]) {
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response(JSON.stringify({ project: 'proj', specs, archived: [] })))));
  render(<HomePage version={0} />);
  await screen.findByRole('heading', { level: 1 });
}

const group = (name: RegExp) => screen.getByRole('region', { name });
const rowsOf = (name: RegExp) => within(group(name)).getAllByRole('link');

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date('2026-12-10T12:00:00'));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  history.replaceState(null, '', '/');
});

describe('cartões do Início', () => {
  it('cada grupo é um cartão com o nome, a contagem e o texto do cabeçalho', async () => {
    await show(PENDENCIAS);
    const attention = group(/^Bloqueios e conferências/);
    expect(attention.tagName).toBe('SECTION');

    expect(within(attention).getByRole('heading', { level: 2 }).textContent).toBe('Bloqueios e conferências2');
    expect(within(attention).getByText('Agente em espera')).toBeTruthy();
    expect(within(group(/^Em execução/)).getByText('Sem ação pendente')).toBeTruthy();
    const approvals = group(/^Aprovações/);
    expect(within(approvals).queryByText('Agente em espera')).toBeNull();
    expect(within(approvals).queryByText('Sem ação pendente')).toBeNull();
  });

  it('só o cartão de Bloqueios e conferências é destacado', async () => {
    await show(PENDENCIAS);
    expect(group(/^Bloqueios e conferências/).hasAttribute('data-urgent')).toBe(true);
    expect(group(/^Aprovações/).hasAttribute('data-urgent')).toBe(false);
    expect(group(/^Em execução/).hasAttribute('data-urgent')).toBe(false);
  });

  it('a contagem de Aprovações conta as aprovações, e não as linhas, e bate com a frase de resumo', async () => {
    await show(TRES_TAREFAS);
    expect(rowsOf(/^Aprovações/)).toHaveLength(1);
    expect(within(group(/^Aprovações/)).getByRole('heading', { level: 2 }).textContent).toBe('Aprovações3');
    expect(Array.from(document.querySelectorAll('p')).some((item) => item.textContent === '3 pendências: 3 aprovações.')).toBe(true);
  });

  it('a tarefa sozinha na spec vira a linha da spec com 1 tarefa, sem citar a tarefa', async () => {
    await show(PENDENCIAS);
    const [row] = rowsOf(/^Aprovações/);
    for (const text of ['Finalizar tarefas', 'SPEC-002', '1 tarefa']) expect(row.textContent).toContain(text);
    expect(row.textContent).not.toContain('TASK-01');
    expect(row.getAttribute('href')).toBe('/specs/SPEC-002');
  });
});

describe('linha do Início: ação e destino', () => {
  it('o botão Abrir fica no bloqueio, o Conferir na conferência e a seta nas demais linhas', async () => {
    await show(PENDENCIAS);
    const [blocked, review] = rowsOf(/^Bloqueios e conferências/);
    expect(blocked.children[4].textContent).toBe('Abrir');
    expect(blocked.getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-01');
    expect(review.children[4].textContent).toBe('Conferir');
    expect(review.getAttribute('href')).toBe('/conferir?spec=SPEC-001&tarefa=TASK-02');
    for (const row of [...rowsOf(/^Aprovações/), ...rowsOf(/^Em execução/)]) {
      expect(row.children[4].tagName.toLowerCase()).toBe('svg');
      expect(row.children[4].textContent).toBe('');
    }
  });

  it('Destravar fica em vermelho e as outras ações não', async () => {
    await show(PENDENCIAS);
    const [blocked, review] = rowsOf(/^Bloqueios e conferências/);
    expect(blocked.children[1].getAttribute('data-tone')).toBe('danger');
    expect(review.children[1].hasAttribute('data-tone')).toBe(false);
  });

  it('a ação tem o ícone do tipo, e a aprovação não tem', async () => {
    await show(PENDENCIAS);
    const [blocked, review] = rowsOf(/^Bloqueios e conferências/);
    expect(blocked.children[1].querySelector('svg')).not.toBeNull();
    expect(review.children[1].querySelector('svg')).not.toBeNull();
    expect(rowsOf(/^Em execução/)[0].children[1].querySelector('svg')).not.toBeNull();
    expect(rowsOf(/^Aprovações/)[0].children[1].querySelector('svg')).toBeNull();
  });

  it('ActionIcon desenha um ícone para cada ação com ícone e nenhum para as demais', () => {
    for (const action of ['Destravar', 'Conferir', 'Em execução', 'Aguarda o agente']) {
      const { container } = render(<ActionIcon action={action} />);
      expect(container.querySelector('svg'), action).not.toBeNull();
      cleanup();
    }
    for (const action of ['Aprovar spec', 'Aprovar tarefas', 'Finalizar tarefas', 'Finalizar spec', 'Aprovar plano']) {
      const { container } = render(<ActionIcon action={action} />);
      expect(container.querySelector('svg'), action).toBeNull();
      cleanup();
    }
  });

  it('a idade continua nas linhas de bloqueio e de conferência', async () => {
    await show(PENDENCIAS);
    const [blocked, review] = rowsOf(/^Bloqueios e conferências/);
    expect(blocked.children[3].textContent).toBe('há 5 dias');
    expect(review.children[3].textContent).toBe('3 evidências');
  });

  it('o motivo do bloqueio fica abaixo do título, no mesmo item', async () => {
    await show(PENDENCIAS);
    const [blocked] = rowsOf(/^Bloqueios e conferências/);
    const title = within(blocked.children[2] as HTMLElement).getByText('Título TASK-01');
    const why = within(blocked.children[2] as HTMLElement).getByText('aguarda o contrato');
    expect(title.nextElementSibling).toBe(why);
  });
});

describe('cartões do Início (CSS)', () => {
  it('o cartão do grupo não tem respiro próprio e corta o que passa da borda arredondada', () => {
    expect(blockOf(css, '.page .group')['padding']).toBe('0');
    expect(blockOf(css, '.page .group')['overflow']).toBe('hidden');
  });

  it('o cartão de Bloqueios e conferências tem a borda e o cabeçalho no roxo do tema', () => {
    expect(blockOf(css, '.page .group[data-urgent]')['border-color']).toBe('var(--primary)');
    expect(blockOf(css, '.page .group[data-urgent] .groupHeader')['background']).toBe('var(--primary-soft)');
  });

  it('as linhas são separadas por um fio, menos a primeira', () => {
    expect(blockOf(css, '.rows .row')['border-top']).toBe('1px solid var(--border)');
    expect(blockOf(css, '.line:first-child .row')['border-top']).toBe('0');
  });

  it('Destravar e o botão da linha usam só as cores do tema', () => {
    expect(blockOf(css, '.act[data-tone="danger"]')['color']).toBe('var(--danger)');
    expect(blockOf(css, '.go')['border']).toBe('1px solid var(--border-strong)');
  });

  it('o motivo do bloqueio é cortado com reticências numa linha', () => {
    expect(blockOf(css, '.why')['text-overflow']).toBe('ellipsis');
    expect(blockOf(css, '.why')['white-space']).toBe('nowrap');
  });

  it('em 400 px o Conferir tudo ocupa a largura toda', () => {
    expect(blockOf(css, '.reviewAll', '(max-width: 719px)')['width']).toBe('100%');
  });

  it('em 400 px a linha tem a ação no alto, o selo e o ID na segunda linha, o título abaixo e o botão de 44 px à direita', () => {
    expect(blockOf(css, '.act', '(max-width: 719px)')['grid-row']).toBe('1');
    expect(blockOf(css, '.rowId', '(max-width: 719px)')['grid-row']).toBe('2');
    expect(blockOf(css, '.text', '(max-width: 719px)')['grid-column']).toBe('1 / 3');
    expect(blockOf(css, '.go', '(max-width: 719px)')['grid-row']).toBe('1 / span 4');
    expect(blockOf(css, '.go', '(max-width: 719px)')['min-height']).toBe('44px');
  });
});
