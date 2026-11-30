import { cleanup, render, screen, within } from '@testing-library/preact';
import { afterEach, describe, expect, it } from 'vitest';
import type { DiffFinding, DiffReviewData } from '../../../shared/api';
import { DiffReview } from './diff-review';

afterEach(cleanup);

const finding = (over: Partial<DiffFinding> = {}): DiffFinding => ({ number: '1', severity: 'bloqueia', location: '`src/a.cpp:42`', problem: 'Leitura síncrona', suggestion: 'Mover a leitura', decision: '', ...over });
const review = (over: Partial<DiffReviewData> = {}): DiffReviewData => ({
  persona: 'performance-mobile',
  round: '2',
  date: '2026-11-30T15:00:00Z',
  diff_hash: 'abc123',
  findings: [
    finding(),
    finding({ number: '2', decision: 'aceitar: só 3 itens', location: '`src/b.kt:7`' }),
    finding({ number: '3', severity: 'recomenda' }),
    finding({ number: '4', severity: 'observa' }),
  ],
  ...over,
});
const rowOf = (number: string) => screen.getAllByRole('row').find((row) => within(row).queryAllByRole('cell')[0]?.textContent === number)!;

describe('DiffReview', () => {
  it('sem revisões não mostra a seção', () => {
    const { container } = render(<DiffReview reviews={[]} />);
    expect(container.innerHTML).toBe('');
  });

  it('mostra o título da seção e um bloco por persona', () => {
    render(<DiffReview reviews={[review(), review({ persona: 'seguranca' })]} />);
    expect(screen.getByRole('heading', { level: 2, name: 'Revisão da diff' })).toBeTruthy();
    expect(screen.getByRole('heading', { level: 3, name: 'performance-mobile' })).toBeTruthy();
    expect(screen.getByRole('heading', { level: 3, name: 'seguranca' })).toBeTruthy();
  });

  it('mostra a rodada, a data e a contagem por severidade', () => {
    render(<DiffReview reviews={[review()]} />);
    const block = screen.getByRole('article');
    expect(block.textContent).toContain('Rodada 2');
    expect(block.textContent).toContain('30/11/2026');
    expect(within(block).getByText('2 bloqueia')).toBeTruthy();
    expect(within(block).getByText('1 recomenda')).toBeTruthy();
    expect(within(block).getByText('1 observa')).toBeTruthy();
  });

  it('mostra severidade, onde, problema, sugestão e decisão de cada achado', () => {
    render(<DiffReview reviews={[review()]} />);
    const table = screen.getByRole('table', { name: 'Achados de performance-mobile' });
    const headers = within(table).getAllByRole('columnheader').map((header) => header.textContent);
    expect(headers).toEqual(['#', 'Severidade', 'Onde', 'Problema', 'Sugestão', 'Decisão']);
    expect(within(table).getAllByRole('row')).toHaveLength(5);
  });

  it('achado bloqueia sem decisão aparece como aguarda decisão', () => {
    render(<DiffReview reviews={[review()]} />);
    expect(rowOf('1').textContent).toContain('Aguarda decisão');
    expect(screen.getAllByText('Aguarda decisão')).toHaveLength(1);
  });

  it('achado com decisão mostra o texto da decisão', () => {
    render(<DiffReview reviews={[review()]} />);
    expect(rowOf('2').textContent).toContain('aceitar: só 3 itens');
  });

  it('achado recomenda ou observa sem decisão mostra traço', () => {
    render(<DiffReview reviews={[review()]} />);
    for (const number of ['3', '4']) {
      const cells = within(rowOf(number)).getAllByRole('cell');
      expect(cells[5].textContent).toBe('—');
      expect(rowOf(number).textContent).not.toContain('Aguarda decisão');
    }
  });

  it('revisão sem achados mostra nenhum achado', () => {
    render(<DiffReview reviews={[review({ findings: [] })]} />);
    expect(screen.getByText('Nenhum achado.')).toBeTruthy();
    expect(screen.queryByRole('table')).toBeNull();
  });

  it('onde aparece em fonte de código sem as crases', () => {
    render(<DiffReview reviews={[review()]} />);
    const code = within(within(rowOf('1')).getAllByRole('cell')[2]).getByText('src/a.cpp:42');
    expect(code.tagName).toBe('CODE');
  });

  it('texto com marcação HTML aparece como texto', () => {
    render(<DiffReview reviews={[review({ findings: [finding({ problem: '<b>negrito</b>' })] })]} />);
    const table = screen.getByRole('table');
    expect(table.querySelector('b')).toBeNull();
    expect(within(table).getByText('<b>negrito</b>')).toBeTruthy();
  });

  it('severidade desconhecida aparece como texto neutro', () => {
    render(<DiffReview reviews={[review({ findings: [finding({ severity: 'urgente' })] })]} />);
    expect(within(rowOf('1')).getByText('urgente')).toBeTruthy();
    expect(screen.getByText('1 urgente')).toBeTruthy();
  });

  it('não tem botões nem campos', () => {
    const { container } = render(<DiffReview reviews={[review()]} />);
    expect(container.querySelector('button, input, select, textarea')).toBeNull();
  });
});
