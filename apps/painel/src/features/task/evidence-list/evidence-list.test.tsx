import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import type { EvidenceReview, FileRef, ManualEvidence, TaskDetail } from '../../../shared/api';
import { contrastRatio } from '../../../theme/contrast';
import { blockOf } from '../../../theme/css-blocks';
import tokensCss from '../../../theme/tokens.css?raw';
import { EvidenceList } from './evidence-list';
import listCss from './evidence-list.module.css?raw';

const STORAGE_KEY = 'vostok.evidencias.visualizacao';

function review(id: string, name: string, status: EvidenceReview['status'], over: Partial<EvidenceReview> = {}): EvidenceReview {
  return { id, name, kind: 'automática', status, reason: '', reviewed_at: '', ...over };
}

function detail(reviews: EvidenceReview[], evidence: FileRef[] = [], verificacao = '', manual: ManualEvidence[] = []): TaskDetail {
  return {
    spec: 'SPEC-001',
    state: { id: 'TASK-02' },
    files: { verificacao },
    evidence: evidence.length ? evidence : reviews.map((item) => ({ name: item.name, path: `x/${item.name}`, size: 1 })),
    manual_evidence: manual,
    reviews,
  };
}

const MIXED = [
  review('EV-01', 'a.txt', 'a conferir'),
  review('EV-02', 'b.txt', 'a conferir'),
  review('EV-03', 'c.txt', 'recusada', { reason: 'falta o total', reviewed_at: '2020-01-03' }),
  review('EV-04', 'saida.txt', 'conferida', { reviewed_at: '2020-01-02' }),
  review('EV-05', 'tela.png', 'sem aval', { kind: 'print' }),
];

const VERIFICATION = ['### Evidências', '', '- `saida.txt` (automática): `cat x`', '  - Título: Testes do quadro passam', ''].join('\n');

beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function showModal() { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close() { this.removeAttribute('open'); };
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});

function mockLog() {
  vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(new Response('$ cmd\n# data: d\n# commit: c\n# código de saída: 0\nok'))));
}

afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.unstubAllGlobals();
});

const summary = () => screen.getByRole('group', { name: 'Filtrar por estado' });
const pill = (name: string) => within(summary()).getByRole('button', { name });
const groupHeadings = () => screen.queryAllByRole('heading', { level: 3 }).map((heading) => (heading.textContent ?? '').replace('›', ''));

describe('EvidenceList', () => {
  it('mostra o resumo com a contagem de cada estado', () => {
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    for (const name of ['2 a conferir', '1 recusada', '2 conferidas']) {
      expect(pill(name).getAttribute('aria-pressed')).toBe('false');
    }
  });

  it('separa as evidências em A conferir, Recusadas e Conferidas, nessa ordem', () => {
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    const headings = groupHeadings();
    expect(headings).toHaveLength(3);
    expect(headings[0]).toContain('A conferir');
    expect(headings[0]).toContain('2');
    expect(headings[1]).toContain('Recusadas');
    expect(headings[2]).toContain('Conferidas');
    const toConfer = screen.getByRole('region', { name: /A conferir/ });
    expect(within(toConfer).getByText('a.txt')).toBeTruthy();
    expect(within(toConfer).queryByText('c.txt')).toBeNull();
  });

  it('recolhe e abre cada categoria', () => {
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    const toggle = screen.getByRole('button', { name: /^A conferir/ });
    expect(toggle.getAttribute('aria-expanded')).toBe('true');
    fireEvent.click(toggle);
    expect(toggle.getAttribute('aria-expanded')).toBe('false');
    expect(screen.getByText('a.txt').closest('[hidden]')).not.toBeNull();
    fireEvent.click(toggle);
    expect(screen.getByText('a.txt').closest('[hidden]')).toBeNull();
  });

  it('mostra na lista o ID, o título, o arquivo, o tipo, o estado e a data', () => {
    render(<EvidenceList detail={detail(MIXED, [], VERIFICATION)} headingId="evidencias" />);
    const row = screen.getByText('Testes do quadro passam').closest('button') as HTMLElement;
    for (const text of ['EV-04', 'saida.txt', 'Log', 'Conferida', '02/01/2020']) {
      expect(within(row).getByText(text)).toBeTruthy();
    }
  });

  it('mostra o nome do arquivo quando não há Título', () => {
    render(<EvidenceList detail={detail([review('EV-01', 'a.txt', 'a conferir')])} headingId="evidencias" />);
    const row = screen.getByText('EV-01').closest('button') as HTMLElement;
    expect(within(row).getAllByText(/a\.txt/).length).toBeGreaterThan(0);
  });

  it('mostra os cards com ID, tipo, título, estado e data, sem preview no log', () => {
    render(<EvidenceList detail={detail(MIXED, [], VERIFICATION)} headingId="evidencias" />);
    fireEvent.click(screen.getByRole('button', { name: 'Cards' }));
    const card = screen.getByText('Testes do quadro passam').closest('button') as HTMLElement;
    for (const text of ['EV-04', 'Log', 'Conferida', '02/01/2020']) expect(within(card).getByText(text)).toBeTruthy();
    expect(card.querySelector('img, video, pre')).toBeNull();
  });

  it('o card do print mostra a miniatura da imagem e a lista não mostra', () => {
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    expect(document.querySelector('img')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Cards' }));
    const thumb = document.querySelector('img') as HTMLImageElement;
    expect(thumb.getAttribute('src')).toBe('/arquivos/x/tela.png');
    expect(thumb.getAttribute('alt')).toBe('');
    expect(document.querySelectorAll('img')).toHaveLength(1);
  });

  it('lembra a visualização escolhida ao recarregar', () => {
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    fireEvent.click(screen.getByRole('button', { name: 'Cards' }));
    expect(localStorage.getItem(STORAGE_KEY)).toBe('cards');
    cleanup();
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    expect(screen.getByRole('button', { name: 'Cards' }).getAttribute('aria-pressed')).toBe('true');
  });

  it('abre na lista com valor salvo inválido ou sem localStorage', () => {
    localStorage.setItem(STORAGE_KEY, 'quadro');
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    expect(screen.getByRole('button', { name: 'Lista' }).getAttribute('aria-pressed')).toBe('true');
    cleanup();
    vi.stubGlobal('localStorage', {
      getItem: () => {
        throw new Error('bloqueado');
      },
      setItem: () => {
        throw new Error('bloqueado');
      },
      clear: () => undefined,
    });
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    expect(screen.getByRole('button', { name: 'Lista' }).getAttribute('aria-pressed')).toBe('true');
    expect(() => fireEvent.click(screen.getByRole('button', { name: 'Cards' }))).not.toThrow();
  });

  it('filtra pelas pills, várias de uma vez, e mostra todas sem nenhuma', () => {
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    fireEvent.click(pill('2 a conferir'));
    expect(pill('2 a conferir').getAttribute('aria-pressed')).toBe('true');
    expect(groupHeadings().map((text) => text.split(/\d/)[0].trim())).toEqual(['A conferir']);
    fireEvent.click(pill('1 recusada'));
    expect(groupHeadings()).toHaveLength(2);
    fireEvent.click(pill('2 a conferir'));
    fireEvent.click(pill('1 recusada'));
    expect(groupHeadings()).toHaveLength(3);
  });

  it('esconde a categoria vazia e mantém o 0 no resumo', () => {
    render(<EvidenceList detail={detail(MIXED.filter((item) => item.status !== 'recusada'))} headingId="evidencias" />);
    expect(pill('0 recusadas')).toBeTruthy();
    expect(screen.queryByRole('heading', { level: 3, name: /Recusadas/ })).toBeNull();
    fireEvent.click(pill('0 recusadas'));
    expect(screen.getByText('Nenhuma evidência nos estados escolhidos.')).toBeTruthy();
  });

  it('mostra a manual sem anexo sem cobrar o arquivo', () => {
    const manual: ManualEvidence = { name: 'foto.png', path: '', size: 0, description: 'Foto do aparelho.', extension: 'png', attached: false };
    render(<EvidenceList detail={detail([], [], '', [manual])} headingId="evidencias" />);
    const row = screen.getByText('foto.png').closest('button') as HTMLElement;
    expect(within(row).getByText('Manual')).toBeTruthy();
    expect(screen.queryByText(/falta anexar/i)).toBeNull();
  });

  it('põe na categoria Conferidas a evidência sem aval e a sem conferência', () => {
    render(<EvidenceList detail={detail([review('EV-01', 'tela.png', 'sem aval', { kind: 'print' })], [{ name: 'tela.png', path: 'x', size: 1 }, { name: 'solta.txt', path: 'y', size: 1 }])} headingId="evidencias" />);
    const done = screen.getByRole('region', { name: /Conferidas/ });
    expect(within(done).getAllByText('Sem aval')).toHaveLength(2);
    expect(within(done).getByText('solta.txt')).toBeTruthy();
  });

  it('mostra Não gerada na linha da evidência não gerada', () => {
    render(<EvidenceList detail={detail([review('EV-01', 'log.txt', 'não gerada', { kind: 'automática' })], [])} headingId="evidencias" />);
    const missing = screen.getByRole('region', { name: /Não geradas/ });
    expect(within(missing).getByText('Não gerada')).toBeTruthy();
    expect(within(missing).queryByText('Sem aval')).toBeNull();
  });

  it('abre o modal ao clicar na linha e no card', async () => {
    mockLog();
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    fireEvent.click(screen.getByText('a.txt').closest('button') as HTMLElement);
    const dialog = await screen.findByRole('dialog', { name: 'a.txt' });
    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(screen.queryByRole('dialog')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Cards' }));
    fireEvent.click(screen.getByText('EV-02').closest('button') as HTMLElement);
    expect(await screen.findByRole('dialog', { name: 'b.txt' })).toBeTruthy();
  });

  it('navega no modal só pelas categorias filtradas', async () => {
    mockLog();
    const reviews = [
      review('EV-01', 'feita.txt', 'conferida', { reviewed_at: '2020-01-02' }),
      review('EV-02', 'volta.txt', 'recusada', { reason: 'falta', reviewed_at: '2020-01-03' }),
      review('EV-03', 'nova.txt', 'a conferir'),
    ];
    render(<EvidenceList detail={detail(reviews)} headingId="evidencias" />);
    fireEvent.click(pill('1 a conferir'));
    fireEvent.click(pill('1 recusada'));
    fireEvent.click(screen.getByText('nova.txt').closest('button') as HTMLElement);
    const dialog = await screen.findByRole('dialog', { name: 'nova.txt' });
    expect(within(dialog).getByText('1 de 2')).toBeTruthy();
    fireEvent.keyDown(dialog, { key: 'ArrowRight' });
    const next = await screen.findByRole('dialog', { name: 'volta.txt' });
    expect(within(next).getByText('2 de 2')).toBeTruthy();
    expect((within(next).getByRole('button', { name: 'Próxima (→)' }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.keyDown(next, { key: 'ArrowRight' });
    expect(screen.queryByRole('dialog', { name: 'feita.txt' })).toBeNull();
  });

  it('mostra o aviso sem evidências e sem resumo', () => {
    render(<EvidenceList detail={detail([])} headingId="evidencias" />);
    expect(screen.getByText('Sem evidências. Geradas na execução da tarefa.')).toBeTruthy();
    expect(screen.queryByRole('group', { name: 'Filtrar por estado' })).toBeNull();
  });

  it('mostra a linha de contagem dos casos manuais', () => {
    const line = 'Casos: 1 passou, 1 falhou, 1 bloqueado, 1 falta';
    render(<EvidenceList detail={{ ...detail(MIXED), manual_cases: line }} headingId="evidencias" />);
    expect(screen.getByText(line).textContent).toBe(`Teste manual ${line}`);
    cleanup();
    for (const manual_cases of [null, undefined]) {
      render(<EvidenceList detail={{ ...detail(MIXED), manual_cases }} headingId="evidencias" />);
      expect(screen.queryByText('Teste manual')).toBeNull();
      cleanup();
    }
  });

  it('separa as bloqueadas e mostra Falta testar', () => {
    const manual = { kind: 'manual' };
    const cases = [review('EV-01', 'a.md', 'falta testar', manual), review('EV-02', 'b.md', 'recusada', manual), review('EV-03', 'c.md', 'bloqueada', manual)];
    render(<EvidenceList detail={detail(cases)} headingId="evidencias" />);
    const region = (name: RegExp) => within(screen.getByRole('region', { name }));
    expect(region(/A conferir/).getByText('Falta testar')).toBeTruthy();
    expect(region(/Bloqueadas/).getByText('c.md')).toBeTruthy();
    expect(region(/Bloqueadas/).getByText('Bloqueada')).toBeTruthy();
    expect(region(/Recusadas/).queryByText('c.md')).toBeNull();
    expect(pill('1 bloqueada').getAttribute('data-category')).toBe('bloqueadas');
    cleanup();
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    expect(within(summary()).queryByRole('button', { name: /bloqueada/ })).toBeNull();
  });

  it('o filtro de bloqueadas ligado continua à vista quando a última sai', () => {
    const manual = { kind: 'manual' };
    const view = render(<EvidenceList detail={detail([review('EV-01', 'a.md', 'bloqueada', manual)])} headingId="evidencias" />);
    fireEvent.click(pill('1 bloqueada'));
    view.rerender(<EvidenceList detail={detail([review('EV-01', 'a.md', 'falta testar', manual)])} headingId="evidencias" />);
    expect(screen.getByText('Nenhuma evidência nos estados escolhidos.')).toBeTruthy();
    fireEvent.click(pill('0 bloqueadas'));
    expect(screen.getByRole('region', { name: /A conferir/ })).toBeTruthy();
    expect(within(summary()).queryByRole('button', { name: /bloqueada/ })).toBeNull();
  });
});

const OTHER_PILLS: [string, Record<string, string>][] = [
  ['a-conferir', { background: 'var(--warning-soft)', color: 'var(--warning)' }],
  ['recusadas', { background: 'var(--danger-soft)', color: 'var(--danger)' }],
  ['conferidas', { background: 'var(--success-soft)', color: 'var(--success)' }],
];

describe('Selo de contagem zero', () => {
  it('o selo de contagem zero usa os tokens do tema e passa de 4,5:1 nos dois temas', () => {
    render(<EvidenceList detail={detail(MIXED)} headingId="evidencias" />);
    expect(pill('0 não geradas').getAttribute('data-category')).toBe('nao-geradas');
    const rule = blockOf(listCss, ".stateFilter[data-category='nao-geradas']");
    expect(rule.background).toBe('var(--surface-muted)');
    expect(rule.color).toBe('var(--text-muted)');
    for (const theme of ["[data-theme='light']", "[data-theme='dark']"]) {
      const tokens = blockOf(tokensCss, theme);
      expect(contrastRatio(tokens['--text-muted'], tokens['--surface-muted']), theme).toBeGreaterThanOrEqual(4.5);
    }
    for (const [category, pair] of OTHER_PILLS) expect(blockOf(listCss, `.stateFilter[data-category='${category}']`)).toEqual(pair);
  });
});
