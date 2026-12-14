import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { acceptEvidence, type EvidenceReview as Review } from '../../../shared/api';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import { zIndex } from '../../../theme/tokens';
import bottomNavCss from '../../../ui/app-shell/bottom-nav.module.css?raw';
import frameCss from './review-frame.module.css?raw';
import { ReviewViewer } from './review-viewer';

vi.mock('../../../shared/api', async (original) => ({
  ...(await original<typeof import('../../../shared/api')>()),
  acceptEvidence: vi.fn(),
  rejectEvidence: vi.fn(),
  withdrawReview: vi.fn(),
}));

const MB = 1024 * 1024;
const LOG = '$ cmd\n# data: d\n# commit: c\n# código de saída: 0\ntest a ... ok\ntest b ... ok\n0 failed\nFAILED x\nFAILED y';

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
  Element.prototype.scrollIntoView = function scrollIntoView() {};
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

type Call = { url: string; init?: RequestInit };

function mockFiles(body: string | (() => Response) = LOG): Call[] {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', vi.fn((url: string, init?: RequestInit) => {
    calls.push({ url, init });
    return Promise.resolve(typeof body === 'string' ? new Response(body) : body());
  }));
  return calls;
}

function entry(over: Omit<Partial<EvidenceEntry>, 'review'> & { review?: Partial<Review> } = {}): EvidenceEntry {
  const name = over.name ?? 'saida.txt';
  const { review, ...rest } = over;
  return {
    name,
    id: 'EV-01',
    title: 'Testes do quadro passam',
    kind: 'automática',
    kindLabel: 'Log',
    category: 'a-conferir',
    file: { name, path: `x/${name}`, size: 100 },
    notes: { proof: 'Os testes do quadro passam.', excerpt: 'as linhas `test a ... ok` e `nada`.', failure: '`panicked` ou `FAILED`.' },
    ...rest,
    review: { name, kind: 'automática', status: 'a conferir', reason: '', tool: 'pnpm', reproduce: 'pnpm exec vitest run', how: '', ...review },
  };
}

function open(current: EvidenceEntry, entries: EvidenceEntry[] = [current]) {
  const onNavigate = vi.fn();
  const onClose = vi.fn();
  const view = render(
    <ReviewViewer spec="SPEC-001" task="TASK-02" taskStatus="executed" entries={entries} current={current} onNavigate={onNavigate} onClose={onClose} />,
  );
  return { ...view, onNavigate, onClose };
}

describe('ReviewViewer', () => {
  it('não usa o elemento dialog e mantém os dois painéis', () => {
    mockFiles();
    const { container } = open(entry());
    expect(container.querySelector('dialog')).toBeNull();
    expect(screen.getByRole('region', { name: 'Explicação' })).toBeTruthy();
    expect(screen.getByRole('region', { name: 'Evidência' })).toBeTruthy();
  });

  it('fecha pelo Esc e pelo botão Fechar', () => {
    mockFiles();
    const { container, onClose } = open(entry());
    fireEvent.click(screen.getByRole('button', { name: 'Fechar (Esc)' }));
    fireEvent.keyDown(container.firstElementChild as Element, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('navega pelas setas e pelos botões', () => {
    mockFiles();
    const first = entry({ name: 'a.txt', id: 'EV-01', title: 'A' });
    const third = entry({ name: 'c.txt', id: 'EV-03', title: 'C' });
    const { container, onNavigate } = open(first, [first, third]);
    fireEvent.click(screen.getByRole('button', { name: 'Próxima (→)' }));
    expect(onNavigate).toHaveBeenLastCalledWith('c.txt');
    fireEvent.keyDown(container.firstElementChild as Element, { key: 'ArrowRight' });
    expect(onNavigate).toHaveBeenCalledTimes(2);
    expect(onNavigate).toHaveBeenLastCalledWith('c.txt');
  });

  it('leva o vídeo ao tempo clicado sem diálogo aberto', () => {
    mockFiles();
    const { container } = open(entry({ name: 'a.webm', kind: 'print', kindLabel: 'Vídeo', notes: { shows: 'o vídeo', whereToLook: 'aos 0:05 abre a janela' } }));
    const video = container.querySelector('video') as HTMLVideoElement;
    fireEvent.click(screen.getByRole('button', { name: '0:05' }));
    expect(video.currentTime).toBe(5);
  });

  it('corta o texto em 1 MB e oferece o link de baixar', async () => {
    const calls = mockFiles(() => new Response('linha', { status: 206, headers: { 'Content-Range': `bytes 0-${MB - 1}/${3 * MB}` } }));
    open(entry({ name: 'grande.log', file: { name: 'grande.log', path: 'x/grande.log', size: 3 * MB } }));
    expect(await screen.findByText(/Mostrando o primeiro 1 MB de 3,0 MB\./)).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Baixar o arquivo inteiro' })).toBeTruthy();
    expect(calls).toHaveLength(1);
    expect((calls[0].init?.headers as Record<string, string>).Range).toBe(`bytes=0-${MB - 1}`);
  });

  it('avisa que o arquivo mudou e fica na mesma evidência', async () => {
    const message = 'A evidência mudou ou a tarefa não está em conferência: recarregue a página.';
    vi.mocked(acceptEvidence).mockReset().mockResolvedValue({ ok: false, status: 409, message });
    const calls = mockFiles();
    const first = entry({ name: 'a.txt', id: 'EV-a.txt', title: 'a.txt', review: { sha256: 'h1' } });
    const last = entry({ name: 'c.txt', id: 'EV-c.txt', title: 'c.txt', review: { sha256: 'h1' } });
    const { onNavigate } = open(first, [first, last]);
    await waitFor(() => expect(calls).toHaveLength(1));
    fireEvent.click(screen.getByRole('button', { name: 'Aceitar' }));
    const popover = screen.getByRole('dialog', { name: 'Aceitar a evidência' });
    fireEvent.click(within(popover).getByRole('button', { name: 'Aceitar' }));
    expect((await screen.findByRole('alert')).textContent).toBe(message);
    await waitFor(() => expect(calls).toHaveLength(2));
    expect(onNavigate).not.toHaveBeenCalled();
  });
});

function layerOf(css: string, selector: string): number {
  const rule = new RegExp(`\\${selector}\\s*\\{[^}]*z-index:\\s*var\\(--z-(\\w+)`).exec(css);
  return zIndex[rule?.[1] as keyof typeof zIndex];
}

describe('camada da tela cheia', () => {
  it('fica acima da barra de navegação do celular', () => {
    expect(layerOf(frameCss, '.overlay')).toBeGreaterThan(layerOf(bottomNavCss, '.root'));
  });
});

function ruleOf(css: string, selector: string): string {
  return new RegExp(`\\${selector}\\s*\\{([^}]*)\\}`).exec(css)?.[1] ?? '';
}

describe('altura da tela cheia', () => {
  it('trava a altura do quadro na janela para o rodapé não sumir', () => {
    const overlay = ruleOf(frameCss, '.overlay');
    expect(overlay).toMatch(/grid-template-rows:\s*minmax\(0,\s*1fr\)/);
    expect(overlay).toMatch(/overflow:\s*hidden/);
    const root = ruleOf(frameCss, '.root');
    expect(root).toMatch(/grid-template-rows:\s*minmax\(0,\s*1fr\)/);
    expect(root).toMatch(/min-height:\s*0/);
    expect(root).toMatch(/height:\s*100%/);
  });
});

