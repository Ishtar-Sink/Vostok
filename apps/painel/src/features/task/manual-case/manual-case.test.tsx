import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import type { EvidenceReview } from '../../../shared/api';
import type { EvidenceEntry, EvidenceNotes } from '../evidence-list/evidence-items';
import { ReviewViewer } from '../evidence-review/review-viewer';

const SCRIPT: EvidenceNotes = {
  prepare: ['Instalar a versão nova.'],
  steps: ['Abrir o jogo.', 'Jogar a fase 4.'],
  before: ['O jogo abre sem proteção.'],
  must: ['O jogo abre protegido.'],
  failsIf: 'O jogo fecha sozinho.',
  edgeItems: ['Sem internet.'],
};
const ORDER = ['Preparar', 'Passos', 'Antes', 'Deve acontecer', 'É falha se', 'Casos de borda'];

interface Attachment {
  etapa: 'antes' | 'depois';
  arquivo: string;
  origem: 'usuario' | 'agente';
  antigo: boolean;
  presente: boolean;
  caminho: string;
}

function attachment(etapa: Attachment['etapa'], arquivo: string, over: Partial<Attachment> = {}): Attachment {
  return { etapa, arquivo, origem: 'usuario', antigo: false, presente: true, caminho: `x/${etapa}/${arquivo}`, ...over };
}

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function mockCase(anexos: Attachment[]) {
  const calls: string[] = [];
  vi.stubGlobal(
    'fetch',
    vi.fn((url: string) => {
      calls.push(url);
      const progress = { id: 'EV-01', arquivo: 'jogo.md', sha256: 'h2', marcas: {}, notas: {}, motivo_sem_antes: '', anexos, avisos: [] };
      return Promise.resolve(new Response(url.endsWith('/andamento') ? JSON.stringify(progress) : 'linha do log\n'));
    }),
  );
  return calls;
}

function entry(notes: EvidenceNotes, over: Partial<EvidenceEntry> = {}): EvidenceEntry {
  const review: EvidenceReview = { id: 'EV-01', name: 'jogo.md', kind: 'manual', status: 'a conferir', reason: '', sha256: 'h1' };
  return { name: 'jogo.md', id: 'EV-01', title: 'Fase inteira', kind: 'manual', kindLabel: 'Manual', category: 'a-conferir', notes, review, ...over };
}

function open(current: EvidenceEntry, archived = false) {
  return render(
    <ReviewViewer spec="SPEC-001" task="TASK-02" taskStatus="executed" entries={[current]} current={current} onNavigate={vi.fn()} onClose={vi.fn()} archived={archived} />,
  );
}

const main = () => within(screen.getByRole('region', { name: 'Evidência' }));
const column = (name: string) => within(main().getByRole('region', { name }));
const headings = () => main().getAllByRole('heading', { level: 3 }).map((item) => item.textContent);

describe('roteiro do teste manual na tela', () => {
  it('mostra as partes do roteiro na ordem definida', async () => {
    mockCase([]);
    open(entry(SCRIPT));
    expect(headings().slice(0, ORDER.length)).toEqual(ORDER);
    const steps = within(main().getByRole('heading', { name: 'Passos' }).parentElement!).getAllByRole('listitem');
    expect(steps.map((item) => item.textContent?.trim())).toEqual(['Abrir o jogo.', 'Jogar a fase 4.']);
    expect(main().getByText('B1. Sem internet.')).toBeTruthy();
    cleanup();
    open(entry({ steps: ['Abrir o jogo.'] }));
    expect(headings()[0]).toBe('Passos');
    expect(headings()).not.toContain('Preparar');
    await main().findByText('Nenhum anexo. Anexar é opcional.');
  });

  it('separa os anexos de antes e de depois em duas colunas', async () => {
    mockCase([attachment('depois', '01-foto.png'), attachment('antes', '01-velha.png'), attachment('depois', '02-fim.png')]);
    open(entry({ steps: ['Abrir o jogo.'] }));
    expect(await main().findByRole('region', { name: 'Antes da mudança' })).toBeTruthy();
    const names = (name: string) => column(name).getAllByRole('heading', { level: 4 }).map((item) => item.textContent);
    expect(names('Antes da mudança')).toEqual(['01-velha.png']);
    expect(names('Depois da mudança')).toEqual(['01-foto.png', '02-fim.png']);
    expect(main().queryByRole('region', { name: 'Anexos' })).toBeNull();
  });

  it('usa uma lista só quando o roteiro não tem antes', async () => {
    mockCase([attachment('depois', '01-foto.png')]);
    open(entry({ ...SCRIPT, before: undefined }));
    expect(await main().findByRole('region', { name: 'Anexos' })).toBeTruthy();
    expect(column('Anexos').getByRole('heading', { name: '01-foto.png' })).toBeTruthy();
    expect(main().queryByRole('region', { name: 'Antes da mudança' })).toBeNull();
    expect(main().queryByRole('radiogroup')).toBeNull();
    expect(main().getByRole('button', { name: 'Anexar arquivo' })).toBeTruthy();
  });

  it('mostra a origem de cada anexo', async () => {
    mockCase([attachment('depois', '01-foto.png'), attachment('depois', '02-saida.zip', { origem: 'agente' })]);
    open(entry({ steps: ['Abrir o jogo.'] }));
    const origin = async (name: string) => within((await main().findByRole('heading', { name })).closest('li') as HTMLElement);
    expect((await origin('01-foto.png')).getByText('Usuário')).toBeTruthy();
    expect((await origin('02-saida.zip')).getByText('Agente')).toBeTruthy();
    expect((await origin('02-saida.zip')).queryByText('Usuário')).toBeNull();
  });

  it('abre imagem e vídeo e texto no próprio caso', async () => {
    const calls = mockCase([attachment('depois', '01-foto.png'), attachment('depois', '02-fase.mp4'), attachment('depois', '03-saida.log'), attachment('depois', '04-tudo.zip')]);
    open(entry(SCRIPT));
    const image = await main().findByRole('img', { name: '01-foto.png' });
    expect(image.getAttribute('src')).toMatch(/^\/arquivos\/x\/depois\/01-foto\.png/);
    expect(main().getByRole('group', { name: 'Vídeo 02-fase.mp4' })).toBeTruthy();
    expect(await main().findByText('linha do log')).toBeTruthy();
    expect(main().getByRole('link', { name: 'Baixar 04-tudo.zip' }).getAttribute('download')).toBe('04-tudo.zip');
    expect(calls.filter((url) => url.startsWith('/arquivos'))).toEqual(['/arquivos/x/depois/03-saida.log']);
  });

  it('avisa o anexo que sumiu da pasta', async () => {
    const calls = mockCase([attachment('depois', '01-saida.log', { presente: false })]);
    open(entry(SCRIPT));
    expect(await main().findByText('O arquivo não está mais na pasta do teste.')).toBeTruthy();
    expect(main().getByRole('heading', { name: '01-saida.log' })).toBeTruthy();
    expect(calls.filter((url) => url.startsWith('/arquivos'))).toEqual([]);
  });

  it('mostra o arquivo antigo como anexo no teste sem roteiro', async () => {
    mockCase([attachment('depois', 'foto.png', { antigo: true, caminho: 'x/evidencias/foto.png' })]);
    open(entry({}, { name: 'foto.png', file: { name: 'foto.png', path: 'x/evidencias/foto.png', size: 9 } }));
    expect(await main().findByRole('region', { name: 'Anexos' })).toBeTruthy();
    expect(column('Anexos').getByRole('img', { name: 'foto.png' }).getAttribute('src')).toMatch(/^\/arquivos\/x\/evidencias\/foto\.png/);
    expect(headings()).toEqual(['Anexos']);
  });

  it('trata o anexo como opcional quando não há nenhum', async () => {
    mockCase([]);
    const manual = { name: 'jogo.md', path: '', size: 0, description: 'Jogar.', extension: 'md', attached: false };
    open(entry(SCRIPT, { manual }));
    await waitFor(() => expect(main().getAllByText('Nenhum anexo. Anexar é opcional.')).toHaveLength(2));
    expect(screen.queryByText(/falta anexar/i)).toBeNull();
    expect(screen.getByText('O caso manual segue o roteiro, sem verificação automática.')).toBeTruthy();
    for (const name of ['1. O jogo abre protegido.', 'B1. Sem internet.']) {
      fireEvent.click(within(main().getByRole('group', { name })).getByRole('button', { name: 'Ok' }));
    }
    expect((screen.getByRole('button', { name: 'Aceitar' }) as HTMLButtonElement).disabled).toBe(false);
  });

  it('mostra o roteiro da tarefa arquivada sem buscar anexos', () => {
    const calls = mockCase([]);
    open(entry(SCRIPT), true);
    expect(headings()).toEqual(ORDER);
    expect(main().getByText('Os anexos deste teste não aparecem na tarefa arquivada.')).toBeTruthy();
    expect(main().queryByRole('button', { name: /Anexar/ })).toBeNull();
    cleanup();
    open(entry({}, { name: 'foto.png', file: { name: 'foto.png', path: 'x/foto.png', size: 9 } }), true);
    expect(main().getByRole('button', { name: 'Ampliar Evidência foto.png' })).toBeTruthy();
    expect(calls).toEqual([]);
  });
});
