import { cleanup, render, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { SpecDetail } from '../../shared/api';
import { HELD, READY, specDetail } from './story-page-fixture';
import { StoryPage } from './story-page';

afterEach(() => { cleanup(); vi.unstubAllGlobals(); history.replaceState(null, '', '/'); });

const json = (body: unknown) => new Response(JSON.stringify(body), { status: 200 });

function open(detail: SpecDetail, { id = 'STO-01', tab = '' } = {}) {
  history.replaceState(null, '', `/historias/SPEC-001/${id}${tab ? `?aba=${tab}` : ''}`);
  const fetcher = vi.fn(() => Promise.resolve(json(detail)));
  vi.stubGlobal('fetch', fetcher);
  return { fetcher, ...render(<StoryPage spec="SPEC-001" story={id} version={0} />) };
}
const section = async (name: string) => within(await screen.findByRole('region', { name }));

describe('página da história', () => {
  it('a página mostra o resumo e o valor da história', async () => {
    const { fetcher } = open(specDetail());
    expect(await screen.findByRole('heading', { level: 1, name: 'Exportar o relatório' })).toBeTruthy();
    expect(fetcher).toHaveBeenCalledWith('/api/specs/SPEC-001');
    expect(screen.getByText('História')).toBeTruthy();
    expect(screen.getByText('Economiza a cópia manual dos números')).toBeTruthy();
    expect(screen.getByText('pronta para o aceite')).toBeTruthy();
    expect(screen.getByRole('link', { name: 'SPEC-001' }).getAttribute('href')).toBe('/specs/SPEC-001');
    expect(screen.getByText('2 de 2 tarefas')).toBeTruthy();
    cleanup();
    open(specDetail(), { id: 'STO-02' });
    expect((await screen.findByRole('link', { name: 'STO-01' })).getAttribute('href')).toBe('/historias/SPEC-001/STO-01');
  });

  it('cada critério mostra as evidências com link para a tarefa', async () => {
    open(specDetail());
    const proofs = await section('Critérios e evidências');
    expect(proofs.getByText('Dado um relatório aberto, quando a pessoa chama exportar, então a planilha é baixada')).toBeTruthy();
    expect(proofs.getByRole('link', { name: 'TASK-01 EV-01 · Testes da planilha' }).getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-01?aba=evidencias&evidencia=EV-01');
    expect(proofs.getByRole('link', { name: 'TASK-02 EV-02 · Tela com a planilha' }).getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-02?aba=evidencias&evidencia=EV-02');
    expect(proofs.getByText('aceita')).toBeTruthy();
    expect(proofs.getByText('aprovada pela máquina, ainda não olhada')).toBeTruthy();
    expect(within(proofs.getByText('CT-02').closest('li') as HTMLElement).getByText('sem evidência')).toBeTruthy();
  });

  it('o print por olhar tem link para conferir', async () => {
    open(specDetail());
    const link = await screen.findByRole('link', { name: '1 print' });
    expect(link.getAttribute('href')).toBe('/conferir?lista=depois&spec=SPEC-001&tarefa=TASK-02&evidencia=EV-02');
    cleanup();
    open(specDetail([{ ...READY, to_look: [] }]));
    await screen.findByText('2 de 2 tarefas');
    expect(screen.queryByRole('link', { name: /print/ })).toBeNull();
  });

  it('a aba Tarefas diz o que não foi entregue', async () => {
    open(specDetail(), { tab: 'tarefas' });
    const list = within(await screen.findByRole('list', { name: 'Tarefas da história' }));
    expect(list.getAllByRole('link').map((link) => link.getAttribute('href'))).toEqual(['/tarefas/SPEC-001/TASK-01', '/tarefas/SPEC-001/TASK-02', '/tarefas/SPEC-001/TASK-03']);
    expect(list.getAllByText('concluída')).toHaveLength(2);
    expect(list.getByText('Não entregue: ninguém usa mais')).toBeTruthy();
  });

  it('a aba Condução mostra as decisões com a origem', async () => {
    open(specDetail(), { tab: 'conducao' });
    const list = within(await screen.findByRole('list', { name: 'Decisões da história' }));
    const rows = list.getAllByRole('listitem').map((row) => row.textContent);
    expect(rows).toHaveLength(3);
    expect(rows[0]).toMatch(/recusada.*07\/01\/2026.*no chat.*falta o total do mês.*TASK-02/);
    expect(rows[1]).toMatch(/aceite anulado.*06\/01\/2026/);
    expect(rows[2]).toMatch(/aceita.*05\/01\/2026.*no painel/);
    expect(screen.getByText('história da vez')).toBeTruthy();
    cleanup();
    open(specDetail([READY, HELD]), { id: 'STO-02', tab: 'conducao' });
    expect(await screen.findByText('Sem decisão ainda.')).toBeTruthy();
    expect(screen.queryByText('história da vez')).toBeNull();
  });

  it('stories_error mostra um aviso no lugar da história', async () => {
    open(specDetail([], { stories: undefined, stories_error: 'arquivo de história ausente: STO-02.yml' }));
    expect(await screen.findByText('Histórias não puderam ser lidas')).toBeTruthy();
    expect(screen.getByText('arquivo de história ausente: STO-02.yml')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Aceitar história' })).toBeNull();
  });

  it('a história que não existe mais avisa', async () => {
    open(specDetail(), { id: 'STO-09' });
    expect(await screen.findByText('Esta história não existe mais')).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Abrir a SPEC-001' }).getAttribute('href')).toBe('/specs/SPEC-001');
  });

  it('a falha na releitura mantém a história na tela', async () => {
    const { fetcher, rerender } = open(specDetail());
    await screen.findByText('2 de 2 tarefas');
    fetcher.mockImplementation(() => Promise.resolve(new Response('', { status: 500 })));
    rerender(<StoryPage spec="SPEC-001" story="STO-01" version={1} />);
    expect(await screen.findByText('Sem atualização: o painel não respondeu.')).toBeTruthy();
    expect(screen.getByText('2 de 2 tarefas')).toBeTruthy();
    cleanup();
    vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response('', { status: 500 }))));
    render(<StoryPage spec="SPEC-001" story="STO-01" version={0} />);
    expect(await screen.findByText('Não foi possível abrir STO-01')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Tentar de novo' })).toBeTruthy();
  });

  it('a página da história não tem violações no axe', async () => {
    for (const tab of ['resumo', 'tarefas', 'conducao']) {
      const { container } = open(specDetail(), { tab });
      await screen.findByRole('heading', { level: 1 });
      const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
      expect(result.violations.map((violation) => violation.id)).toEqual([]);
      cleanup();
    }
  });
});
