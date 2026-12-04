import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/preact';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { AllSettings, CatalogSetting } from '../../../shared/api';
import { PilotPage } from './pilot-page';

const FILES = ['autonomy', 'main', 'tasks', 'documents', 'specs', 'models', 'sequences', 'reviews', 'context', 'harness', 'personas'];

function key(partial: Partial<CatalogSetting> & Pick<CatalogSetting, 'chave' | 'arquivo' | 'tipo' | 'rotulo' | 'grupo' | 'valor'>): CatalogSetting {
  return { ajuda: `Ajuda de ${partial.rotulo}`, estrutural: false, ...partial };
}

const FIXTURE: AllSettings = {
  arquivos: Object.fromEntries(FILES.map((name) => [`${name}.yml`, `sha-${name}`])),
  chaves: [
    key({ chave: 'autonomy.max_decisions', arquivo: 'autonomy.yml', tipo: 'numero', rotulo: 'Limite de decisões', grupo: 'Autonomia', valor: 0 }),
    key({ chave: 'autonomy.evidence_review', arquivo: 'autonomy.yml', tipo: 'opcoes', rotulo: 'Quem confere as evidências', grupo: 'Autonomia', opcoes: ['usuario', 'coordenador'], valor: 'usuario' }),
    key({ chave: 'main.review.task', arquivo: 'main.yml', tipo: 'booleano', rotulo: 'Revisar a tarefa', grupo: 'Revisões', valor: true }),
    key({ chave: 'tasks.regression_alert', arquivo: 'tasks.yml', tipo: 'lista', rotulo: 'Palavras de alerta', grupo: 'Tarefas', valor: ['FAILED', 'error'] }),
    key({ chave: 'tasks.change_subsection', arquivo: 'tasks.yml', tipo: 'texto', rotulo: 'Subseção de mudanças', grupo: 'Tarefas', estrutural: true, aviso: 'Mudar isto quebra as tarefas existentes.', valor: 'Mudar' }),
    key({ chave: 'documents.brand.name', arquivo: 'documents.yml', tipo: 'texto', rotulo: 'Nome da marca', grupo: 'Documentos', skill: { nome: 'customize-documents', pedido: 'customize a marca dos documentos' }, valor: 'Vostok' }),
    key({ chave: 'specs.front_matter', arquivo: 'specs.yml', tipo: 'bloco', rotulo: 'Cabeçalho da spec', grupo: 'Specs', valor: 'id: SPEC\nstatus: draft' }),
    key({ chave: 'models.profiles', arquivo: 'models.yml', tipo: 'yaml', rotulo: 'Perfis de modelo', grupo: 'Modelos', valor: 'padrao:\n  modelo: sonnet' }),
  ],
};

function mockRead(...bodies: Array<{ status: number; body: unknown }>) {
  let call = 0;
  const fake = vi.fn((_url: string, _init?: RequestInit) => {
    const item = bodies[Math.min(call, bodies.length - 1)];
    call += 1;
    return Promise.resolve(new Response(JSON.stringify(item.body), { status: item.status }));
  });
  vi.stubGlobal('fetch', fake);
  return fake;
}

const ok = { status: 200, body: FIXTURE };

async function open(pilot: 1 | 2 | 3) {
  const fake = mockRead(ok);
  render(<PilotPage pilot={pilot} />);
  await screen.findByRole('note');
  await waitFor(() => expect(screen.queryByText('Carregando as configurações')).toBeNull());
  return fake;
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe('Pilotos de exibição', () => {
  it('piloto 1 mostra um grupo por vez com a lista de grupos', async () => {
    await open(1);
    const nav = screen.getByRole('navigation', { name: 'Grupos de configuração' });
    expect(within(nav).getAllByRole('button')).toHaveLength(6);
    expect(screen.getByLabelText('Limite de decisões')).toBeTruthy();
    expect(screen.queryByText('Revisar a tarefa')).toBeNull();
    fireEvent.click(within(nav).getByRole('button', { name: /Autonomia/ }));
    expect((screen.getByLabelText('Limite de decisões') as HTMLInputElement).value).toBe('0');
  });

  it('piloto 2 mostra todos os grupos e filtra pela busca', async () => {
    await open(2);
    expect(document.querySelectorAll('details[id]').length).toBe(6);
    fireEvent.input(screen.getByLabelText('Buscar configuração'), { target: { value: 'decis' } });
    expect(document.querySelectorAll('details[id]').length).toBe(1);
    expect(screen.getByRole('status').textContent).toContain('1 de');
    expect(screen.getByText('Autonomia', { exact: false })).toBeTruthy();
  });

  it('piloto 3 mostra a tabela com filtros', async () => {
    await open(3);
    const table = screen.getByRole('table', { name: 'Todas as configurações' });
    expect(within(table).getAllByRole('row')).toHaveLength(FIXTURE.chaves.length + 1);
    fireEvent.click(screen.getByLabelText('Só estruturais'));
    expect(within(table).getAllByRole('row')).toHaveLength(2);
    expect(within(table).getAllByText('tasks.change_subsection').length).toBeGreaterThan(0);
    fireEvent.click(screen.getByLabelText('Só estruturais'));
    fireEvent.click(screen.getByLabelText('Só com pedido ao chat'));
    expect(within(table).getAllByRole('row')).toHaveLength(2);
    expect(within(table).getByText('customize a marca dos documentos')).toBeTruthy();
    expect(within(table).getAllByText('documents.brand.name').length).toBeGreaterThan(0);
  });

  it('os três pilotos são organizados de forma diferente', async () => {
    const seen: Array<[boolean, boolean, boolean]> = [];
    for (const pilot of [1, 2, 3] as const) {
      await open(pilot);
      seen.push([
        screen.queryByRole('navigation', { name: 'Grupos de configuração' }) !== null,
        screen.queryByLabelText('Buscar configuração') !== null,
        screen.queryByRole('table', { name: 'Todas as configurações' }) !== null,
      ]);
      cleanup();
    }
    expect(seen).toEqual([[true, false, false], [false, true, false], [false, false, true]]);
  });

  it('mudar um valor num piloto não grava nada', async () => {
    for (const pilot of [1, 2, 3] as const) {
      const fake = await open(pilot);
      if (pilot === 1) fireEvent.click(within(screen.getByRole('navigation', { name: 'Grupos de configuração' })).getByRole('button', { name: /Autonomia/ }));
      const number = screen.getByLabelText('Limite de decisões') as HTMLInputElement;
      fireEvent.input(number, { target: { value: '5' } });
      fireEvent.change(number, { target: { value: '5' } });
      expect((screen.getByLabelText('Limite de decisões') as HTMLInputElement).value).toBe('5');
      if (pilot === 1) fireEvent.click(within(screen.getByRole('navigation', { name: 'Grupos de configuração' })).getByRole('button', { name: /Revisões/ }));
      if (pilot === 1) fireEvent.click(screen.getByRole('switch', { name: 'Revisar a tarefa' }));
      else {
        fireEvent.click(screen.getByRole('switch', { name: 'Revisar a tarefa' }));
        expect(screen.getByRole('switch', { name: 'Revisar a tarefa' }).getAttribute('aria-checked')).toBe('false');
      }
      if (pilot === 1) fireEvent.click(within(screen.getByRole('navigation', { name: 'Grupos de configuração' })).getByRole('button', { name: /Tarefas/ }));
      const tag = screen.getByRole('combobox', { name: 'Palavras de alerta' });
      fireEvent.input(tag, { target: { value: 'novo' } });
      fireEvent.keyDown(tag, { key: 'Enter' });
      expect(screen.getByText('novo')).toBeTruthy();
      expect(screen.getByText(/Piloto de exibição/)).toBeTruthy();
      for (const call of fake.mock.calls) {
        expect(call[0]).toBe('/api/configuracoes');
        expect((call[1]?.method ?? 'GET').toUpperCase()).toBe('GET');
      }
      cleanup();
    }
  });

  it('mostra o aviso da chave estrutural e o pedido da skill', async () => {
    await open(2);
    expect(screen.getByText('Estrutural')).toBeTruthy();
    expect(screen.getByText('Mudar isto quebra as tarefas existentes.')).toBeTruthy();
    expect(screen.getByRole('button', { name: /Copiar o pedido/ })).toBeTruthy();
    expect(screen.getByText('customize a marca dos documentos')).toBeTruthy();
  });

  it('mostra o erro da leitura com Tentar de novo', async () => {
    mockRead({ status: 500, body: {} }, ok);
    render(<PilotPage pilot={2} />);
    await screen.findByText('Não foi possível ler as configurações');
    fireEvent.click(screen.getByRole('button', { name: 'Tentar de novo' }));
    await screen.findByLabelText('Buscar configuração');
    expect(screen.getByLabelText('Limite de decisões')).toBeTruthy();
  });
});
