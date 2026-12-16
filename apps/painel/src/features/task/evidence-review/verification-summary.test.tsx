import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import frameCss from './review-frame.module.css?raw';
import { ReviewExplanation } from './review-explanation';
import { checksOf, failureChecksOf, snippetsOf } from './snippet-checks';

afterEach(cleanup);

const LOG = '$ cmd\n# data: d\n# commit: c\n# código de saída: 0\ntest a ... ok\ntest b ... ok';

function entry(over: Partial<EvidenceEntry> = {}): EvidenceEntry {
  const name = over.name ?? 'saida.txt';
  return {
    name,
    id: 'EV-01',
    title: 'Evidência',
    kind: 'automática',
    kindLabel: 'Log',
    category: 'a-conferir',
    file: { name, path: `x/${name}`, size: 100 },
    notes: { proof: 'Prova.' },
    review: { name, kind: 'automática', status: 'a conferir', reason: '', tool: 'pnpm', reproduce: '', how: '' },
    ...over,
  };
}

function explain(current: EvidenceEntry, log: string, exitCode: string | null) {
  render(
    <ReviewExplanation
      entry={current}
      checks={{
        excerpt: checksOf(log, snippetsOf(current.notes.excerpt), true),
        failure: failureChecksOf(log, current.notes.failure, current.notes.excerpt),
      }}
      exitCode={exitCode}
      logNote=""
      active={null}
      onSelect={vi.fn()}
      copied={{ text: '', ok: true }}
      onSeek={vi.fn()}
    />,
  );
}

const summary = () => screen.getByRole('heading', { name: 'Verificação automática' }).closest('section') as HTMLElement;
const block = (title: string) => screen.getByRole('heading', { name: title }).closest('section') as HTMLElement;

describe('VerificationSummary', () => {
  it('mostra o resumo sem divergência de um log com saída 0 e todos os trechos', () => {
    explain(entry({ notes: { proof: 'p', excerpt: '`test a ... ok` e `test b ... ok`', failure: '`panicked`' } }), LOG, '0');
    const box = within(summary());
    expect(box.getByText('Código de saída')).toBeTruthy();
    expect(box.getByText('Código de saída').nextElementSibling?.textContent).toBe('0');
    expect(box.getByText('2 de 2 encontrados')).toBeTruthy();
    expect(box.getByText('nenhum encontrado')).toBeTruthy();
    expect(box.getByText('sem divergência')).toBeTruthy();
  });

  it('mostra divergência no diff com sinal de falha encontrado', () => {
    explain(entry({ name: 'a.diff', kind: 'diff', kindLabel: 'Diff', notes: { proof: 'p', excerpt: '`+linha nova`', failure: '`FAILED`' } }), '+linha nova\n+FAILED x', null);
    const box = within(summary());
    expect(box.getByText('não registrado')).toBeTruthy();
    expect(box.getByText('1 encontrado')).toBeTruthy();
    expect(box.getByText('divergência')).toBeTruthy();
  });

  it('o resumo é uma tabela com o veredito no cabeçalho', () => {
    explain(entry({ notes: { proof: 'p', excerpt: '`test a ... ok` e `sumiu`', failure: '`panicked`' } }), LOG, '0');
    const head = screen.getByRole('heading', { name: 'Verificação automática' }).parentElement as HTMLElement;
    expect(head.textContent).toBe('Verificação automáticadivergência');
    const rows = [...summary().querySelectorAll('dl > div')].map((row) => [row.querySelector('dt')?.textContent, row.querySelector('dd')?.textContent, row.querySelector('dd')?.className]);
    expect(rows).toEqual([
      ['Código de saída', '0', expect.stringMatching(/good/)],
      ['Trecho esperado', '1 de 2 encontrados', expect.stringMatching(/bad/)],
      ['Sinais de falha', 'nenhum encontrado', expect.stringMatching(/good/)],
    ]);
  });

  it('a explicação usa o fundo da superfície e a evidência, o da página', () => {
    const rule = (name: string) => new RegExp(`\\n\\.${name} \\{([^}]*)\\}`).exec(frameCss)?.[1] ?? '';
    expect(rule('side')).toMatch(/background: var\(--surface\);/);
    expect(rule('main')).toMatch(/background: var\(--bg\);/);
  });

  it('a explicação mais alta que a tela rola, sem encolher o resumo', () => {
    expect(/\n\.side \{([^}]*)\}/.exec(frameCss)?.[1]).toMatch(/grid-auto-rows: max-content;/);
  });

  it('diz que a conferência é visual no print e no vídeo', () => {
    for (const [name, kindLabel] of [['tela.png', 'Print'], ['a.webm', 'Vídeo']] as const) {
      explain(entry({ name, kind: 'print', kindLabel, notes: { proof: 'p' } }), '', null);
      expect(within(summary()).getByText(`Conferência visual: compare a ${kindLabel === 'Vídeo' ? 'gravação' : 'imagem'} com “Onde olhar”.`)).toBeTruthy();
      expect(within(summary()).getByText('não se aplica')).toBeTruthy();
      expect(within(summary()).queryByText('sem divergência')).toBeNull();
      expect(within(summary()).queryByText('divergência')).toBeNull();
      cleanup();
    }
  });

  it('conta os textos não buscados no resumo', () => {
    explain(entry({ notes: { proof: 'p', excerpt: '`+`' } }), LOG, '0');
    const box = within(summary());
    expect(box.getByText('Textos não buscados').nextElementSibling?.textContent).toBe('1');
  });
});

describe('NotApplicable', () => {
  it('mostra Não se aplica com o motivo quando falta o Trecho ou a Falha', () => {
    explain(entry({ notes: { proof: 'p' } }), LOG, '0');
    expect(within(block('Trecho esperado')).getByText('Não se aplica: a tarefa não escreveu um Trecho para buscar.')).toBeTruthy();
    expect(within(block('Sinais de falha')).getByText('Não se aplica: a tarefa não escreveu uma Falha para buscar.')).toBeTruthy();
    cleanup();
    explain(entry({ notes: { proof: 'p', excerpt: 'o resumo final' } }), LOG, '0');
    expect(within(block('Trecho esperado')).getByText('Não se aplica: o Trecho não tem texto entre crases para buscar.')).toBeTruthy();
  });

  it('não mostra Não se aplica quando há texto para buscar', () => {
    explain(entry({ notes: { proof: 'p', excerpt: '`test a ... ok`', failure: '`panicked`' } }), LOG, '0');
    expect(document.body.textContent).not.toContain('Não se aplica');
  });
});
