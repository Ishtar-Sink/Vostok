import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { DataTable, PrimaryCell, ProgressCell, type Column, type RowGroups } from './data-table';
import css from './data-table.module.css?raw';

afterEach(cleanup);

interface Row { id: string; n: number }

const colunas: Column<Row>[] = [
  { id: 'id', header: 'ID', cell: (r) => r.id, primary: true },
  { id: 'n', header: 'Total', cell: (r) => String(r.n), align: 'end' },
];
const linhas: Row[] = [{ id: 'SPEC-1', n: 3 }, { id: 'SPEC-2', n: 5 }];

function tabela(extra: Partial<Parameters<typeof DataTable<Row>>[0]> = {}) {
  return <DataTable caption="Specs" columns={colunas} rows={linhas} rowKey={(r) => r.id} {...extra} />;
}

describe('DataTable', () => {
  it('a tabela tem legenda, cabeçalhos de coluna e uma linha por item', () => {
    render(tabela());
    expect(screen.getByRole('table', { name: 'Specs' })).toBeTruthy();
    expect(screen.getAllByRole('columnheader')).toHaveLength(2);
    expect(screen.getAllByRole('row')).toHaveLength(3);
  });

  it('a coluna alinhada ao fim marca data-align', () => {
    render(tabela());
    expect(screen.getByRole('cell', { name: '3' }).getAttribute('data-align')).toBe('end');
  });

  it('cada célula leva o rótulo da coluna', () => {
    render(tabela());
    expect(screen.getByRole('cell', { name: '3' }).getAttribute('data-label')).toBe('Total');
  });

  it('a coluna principal marca data-primary', () => {
    render(tabela());
    expect(screen.getByRole('cell', { name: 'SPEC-1' }).hasAttribute('data-primary')).toBe(true);
    expect(screen.getByRole('cell', { name: '3' }).hasAttribute('data-primary')).toBe(false);
  });

  it('sem linhas mostra o conteúdo de empty', () => {
    render(tabela({ rows: [], empty: <p>Vazio</p> }));
    expect(screen.getByText('Vazio')).toBeTruthy();
    expect(screen.queryByRole('table')).toBeNull();
  });

  it('rowHref navega ao clicar fora de links', () => {
    render(tabela({ rowHref: (r) => '/specs/' + r.id }));
    fireEvent.click(screen.getByText('5'));
    expect(window.location.pathname).toBe('/specs/SPEC-2');
    window.history.replaceState(null, '', '/');
  });

  it('PrimaryCell mostra o ID e o título com link', () => {
    render(<PrimaryCell id="SPEC-1" title="Casca" href="/specs/SPEC-1" />);
    const link = screen.getByRole('link');
    expect(link.getAttribute('href')).toBe('/specs/SPEC-1');
    expect(within(link).getByText('SPEC-1')).toBeTruthy();
    expect(within(link).getByText('Casca')).toBeTruthy();
  });

  it('ProgressCell mostra a contagem e a dica', () => {
    const { unmount } = render(<ProgressCell done={2} total={5} />);
    expect(screen.getByText('2/5').closest('[title]')?.getAttribute('title')).toBe('2 de 5 concluídas');
    unmount();
    render(<ProgressCell done={0} total={0} />);
    expect(screen.getByText('—')).toBeTruthy();
  });

  it('a fonte do ID e o raio vêm dos tokens', () => {
    expect(css).toContain('font-family: var(--font-mono)');
    expect(css).toMatch(/\.frame\s*\{[^}]*border-radius:\s*var\(--radius-lg\)/);
  });

  it('coluna ordenável mostra um botão com aria-sort e chama onToggle', () => {
    const onToggle = vi.fn();
    const colunasOrdenaveis: Column<Row>[] = [
      { id: 'id', header: 'ID', cell: (r) => r.id },
      { id: 'wave', header: 'Onda', cell: () => '1', sort: { direction: 'ascending', onToggle } },
    ];
    render(<DataTable caption="t" columns={colunasOrdenaveis} rows={[{ id: 'a', n: 1 }]} rowKey={(r) => r.id} />);
    expect(screen.getByRole('columnheader', { name: 'Onda' }).getAttribute('aria-sort')).toBe('ascending');
    fireEvent.click(screen.getByRole('button', { name: 'Onda' }));
    expect(onToggle).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('button', { name: 'ID' })).toBeNull();
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(<main>{tabela({ rowHref: (r) => '/specs/' + r.id })}</main>);
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });

  describe('DataTable, ação da linha', () => {
    afterEach(() => {
      vi.restoreAllMocks();
      window.history.replaceState(null, '', '/');
    });

    it('a linha com destino recebe foco e abre com Enter e com espaço', () => {
      render(tabela({ rowHref: (r) => '/specs/' + r.id }));
      const row = screen.getAllByRole('row')[2];
      expect(row.getAttribute('tabindex')).toBe('0');
      fireEvent.keyDown(row, { key: 'Enter' });
      expect(window.location.pathname).toBe('/specs/SPEC-2');
      window.history.replaceState(null, '', '/');
      fireEvent.keyDown(row, { key: ' ' });
      expect(window.location.pathname).toBe('/specs/SPEC-2');
    });

    it('a tecla dentro de um botão da linha não aciona a linha', () => {
      const colunasComBotao: Column<Row>[] = [
        { id: 'id', header: 'ID', cell: (r: Row) => <button type="button">{r.id}</button> },
      ];
      render(<DataTable caption="Specs" columns={colunasComBotao} rows={linhas} rowKey={(r) => r.id} rowHref={(r) => '/specs/' + r.id} />);
      fireEvent.keyDown(screen.getByRole('button', { name: 'SPEC-2' }), { key: 'Enter' });
      expect(window.location.pathname).toBe('/');
    });

    it('com texto selecionado o clique não navega', () => {
      vi.spyOn(window, 'getSelection').mockReturnValue({ toString: () => 'SPEC' } as unknown as Selection);
      render(tabela({ rowHref: (r) => '/specs/' + r.id }));
      fireEvent.click(screen.getByText('5'));
      expect(window.location.pathname).toBe('/');
    });

    it('onRowActivate troca o destino da linha', () => {
      const onRowActivate = vi.fn();
      render(tabela({ rowHref: (r) => '/specs/' + r.id, onRowActivate }));
      fireEvent.click(screen.getByText('5'));
      expect(onRowActivate).toHaveBeenCalledWith(linhas[1]);
      expect(window.location.pathname).toBe('/');
      fireEvent.keyDown(screen.getAllByRole('row')[1], { key: 'Enter' });
      expect(onRowActivate).toHaveBeenCalledWith(linhas[0]);
    });

    it('rowExpanded vira aria-expanded na linha', () => {
      render(tabela({ onRowActivate: () => {}, rowExpanded: (r) => (r.id === 'SPEC-1' ? true : undefined) }));
      expect(screen.getAllByRole('row')[1].getAttribute('aria-expanded')).toBe('true');
      expect(screen.getAllByRole('row')[2].hasAttribute('aria-expanded')).toBe(false);
      expect(screen.getByRole('treegrid', { name: 'Specs' })).toBeTruthy();
    });

    it('rowLevel vira aria-level na linha', () => {
      const { unmount } = render(tabela({ rowLevel: (r) => (r.n > 3 ? 2 : 1) }));
      expect(screen.getAllByRole('row').slice(1).map((row) => row.getAttribute('aria-level'))).toEqual(['1', '2']);
      unmount();
      render(tabela());
      for (const row of screen.getAllByRole('row')) expect(row.hasAttribute('aria-level')).toBe(false);
    });

    it('hideHeader esconde o rótulo só da vista', () => {
      const colunasComAcao: Column<Row>[] = [...colunas, { id: 'abrir', header: 'Abrir', hideHeader: true, cell: () => 'x' }];
      render(<DataTable caption="Specs" columns={colunasComAcao} rows={linhas} rowKey={(r) => r.id} />);
      expect(screen.getByRole('columnheader', { name: 'Abrir' }).querySelector('span')?.className).toContain('caption');
    });

    it('o contorno de foco da linha fica nas células', () => {
      expect(css).toMatch(/tr\[data-link\]:focus-visible td \{ box-shadow: inset 0 2px 0 var\(--primary\), inset 0 -2px 0 var\(--primary\); \}/);
    });
  });
});

describe('DataTable em grupos', () => {
  const grupos: RowGroups<Row> = {
    of: (r) => (r.n > 3 ? 'grande' : 'pequeno'),
    header: (key, rows) => <button type="button">{`${key}: ${String(rows.length)}`}</button>,
    isOpen: (key) => key !== 'pequeno',
  };

  it('cada grupo começa por uma linha de cabeçalho que ocupa todas as colunas', () => {
    const { container } = render(tabela({ groups: { ...grupos, isOpen: () => true } }));
    const cabecalhos = container.querySelectorAll('tr[data-group]');
    expect(cabecalhos).toHaveLength(2);
    expect(cabecalhos[0].querySelector('td')?.getAttribute('colspan')).toBe('2');
    expect(Array.from(cabecalhos).map((tr) => tr.textContent)).toEqual(['pequeno: 1', 'grande: 1']);
    expect(Array.from(container.querySelectorAll('tbody tr')).map((tr) => tr.textContent)).toEqual(['pequeno: 1', 'SPEC-13', 'grande: 1', 'SPEC-25']);
  });

  it('o grupo recolhido mostra só o cabeçalho', () => {
    render(tabela({ groups: grupos }));
    expect(screen.queryByText('SPEC-1')).toBeNull();
    expect(screen.getByText('SPEC-2')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'pequeno: 1' })).toBeTruthy();
  });

  it('o cabeçalho do grupo não é linha de dado nem abre a linha por clique', () => {
    const { container } = render(tabela({ groups: grupos, rowHref: (r) => `/x/${r.id}` }));
    const cabecalho = container.querySelector('tr[data-group]') as HTMLElement;
    expect(cabecalho.hasAttribute('data-link')).toBe(false);
    expect(cabecalho.hasAttribute('tabindex')).toBe(false);
    expect((screen.getByText('SPEC-2').closest('tr') as HTMLElement).hasAttribute('data-link')).toBe(true);
  });

  it('o estilo dá fundo próprio ao cabeçalho do grupo e o torna uma faixa no celular', () => {
    expect(css).toMatch(/\.table tr\[data-group\] td \{[^}]*padding: 0;[^}]*background: var\(--surface-muted\);/);
    expect(css).toMatch(/@media \(max-width: 720px\) \{[\s\S]*\.table tr\[data-group\] \{[^}]*display: block;[^}]*padding: 0;/);
  });
});
