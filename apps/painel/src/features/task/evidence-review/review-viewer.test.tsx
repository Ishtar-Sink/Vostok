import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { acceptEvidence, withdrawReview, type EvidenceReview as Review } from '../../../shared/api';
import type { EvidenceEntry } from '../evidence-list/evidence-items';
import { blockOf } from '../../../theme/css-blocks';
import { zIndex } from '../../../theme/tokens';
import bottomNavCss from '../../../ui/app-shell/bottom-nav.module.css?raw';
import actionsCss from './evidence-review.module.css?raw';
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

  it('limita a largura do quadro à janela para o selo do tipo não empurrar o X', () => {
    expect(ruleOf(frameCss, '.frame')).toMatch(/grid-template-columns:\s*minmax\(0,\s*1fr\)/);
  });
});


describe('Navegação da fila', () => {
  function openInQueue(
    queue: {
      position: string;
      onPrevious?: () => void;
      onNext?: () => void;
      onDecided: (action: 'aceitar' | 'recusar') => boolean;
      onSkip?: () => boolean;
      onWithdrawn?: () => void;
    },
    current = entry({ review: { sha256: 'h1' } }),
    origin?: { taskTitle: string },
  ) {
    const onNavigate = vi.fn();
    const view = render(
      <ReviewViewer spec="SPEC-001" task="TASK-02" taskStatus="executed" entries={[current]} current={current} onNavigate={onNavigate} onClose={vi.fn()} queue={queue} origin={origin} />,
    );
    return { ...view, onNavigate };
  }

  async function acceptCurrent() {
    fireEvent.click(screen.getByRole('button', { name: 'Aceitar' }));
    fireEvent.click(within(screen.getByRole('dialog', { name: 'Aceitar a evidência' })).getByRole('button', { name: 'Aceitar' }));
  }

  it('mostra as teclas S, R e A nos botões da fila sem mudar o nome deles', () => {
    mockFiles();
    const queued = openInQueue({ position: '1 de 2', onDecided: vi.fn(), onSkip: vi.fn() });
    for (const [name, key] of [['Pular', 'S'], ['Recusar', 'R'], ['Aceitar', 'A']]) {
      const hint = within(screen.getByRole('button', { name })).getByText(key);
      expect(hint.tagName).toBe('KBD');
      expect(hint.getAttribute('aria-hidden')).toBe('true');
    }
    queued.unmount();
    const alone = open(entry({ review: { sha256: 'h1' } }));
    expect(alone.container.querySelector('kbd')).toBeNull();
  });

  it('mostra a spec e a tarefa com link e o tipo ao lado do ID', () => {
    mockFiles();
    const queued = openInQueue({ position: '1 de 2', onDecided: vi.fn() }, entry({ review: { sha256: 'h1' } }), { taskTitle: 'Casca nova' });
    const link = screen.getByRole('link', { name: 'SPEC-001 · TASK-02' });
    expect(link.getAttribute('href')).toBe('/tarefas/SPEC-001/TASK-02');
    expect(link.parentElement?.textContent).toBe('SPEC-001 · TASK-02 · Casca nova');
    expect(within(screen.getByText('EV-01')).getByText('Log')).toBeTruthy();
    queued.unmount();
    openInQueue({ position: '1 de 2', onDecided: vi.fn() });
    expect(screen.queryByRole('link')).toBeNull();
    expect(screen.queryByText('Log')).toBeNull();
  });

  it('mostra a posição da fila e navega pelas funções dela', () => {
    mockFiles();
    const onPrevious = vi.fn();
    const onNext = vi.fn();
    const { container, onNavigate } = openInQueue({ position: '2 de 5', onPrevious, onNext, onDecided: vi.fn() });
    expect(screen.getByText('2 de 5')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Próxima (→)' }));
    expect(onNext).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(container.firstElementChild!, { key: 'ArrowLeft' });
    expect(onPrevious).toHaveBeenCalledTimes(1);
    expect(onNavigate).not.toHaveBeenCalled();
  });

  it('desliga o botão sem a função da fila', () => {
    mockFiles();
    openInQueue({ position: '1 de 5', onNext: vi.fn(), onDecided: vi.fn() });
    expect((screen.getByRole('button', { name: 'Anterior (←)' }) as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByRole('button', { name: 'Próxima (→)' }) as HTMLButtonElement).disabled).toBe(false);
  });

  it('entrega a decisão à fila depois de aceitar', async () => {
    mockFiles();
    vi.mocked(acceptEvidence).mockResolvedValue({ ok: true });
    const onDecided = vi.fn();
    const { onNavigate } = openInQueue({ position: '1 de 2', onDecided });
    await acceptCurrent();
    await waitFor(() => expect(onDecided).toHaveBeenCalledWith('aceitar'));
    expect(onNavigate).not.toHaveBeenCalled();
  });

  it('A abre o aceite e R a recusa só com a fila', () => {
    mockFiles();
    const alone = open(entry());
    fireEvent.keyDown(alone.container.firstElementChild!, { key: 'a' });
    expect(screen.queryByRole('dialog')).toBeNull();
    alone.unmount();

    const { container } = openInQueue({ position: '1 de 2', onDecided: vi.fn() });
    fireEvent.keyDown(container.firstElementChild!, { key: 'a' });
    expect(screen.getByRole('dialog', { name: 'Aceitar a evidência' })).toBeTruthy();
    fireEvent.click(within(screen.getByRole('dialog', { name: 'Aceitar a evidência' })).getByRole('button', { name: 'Cancelar' }));
    fireEvent.keyDown(container.firstElementChild!, { key: 'r' });
    expect(screen.getByRole('dialog', { name: 'Recusar a evidência' })).toBeTruthy();
  });

  it('S e o botão Pular entregam o pulo à fila', () => {
    mockFiles();
    const onSkip = vi.fn();
    const { container } = openInQueue({ position: '1 de 1', onDecided: vi.fn(), onSkip });
    fireEvent.keyDown(container.firstElementChild!, { key: 's' });
    fireEvent.click(screen.getByRole('button', { name: 'Pular' }));
    expect(onSkip).toHaveBeenCalledTimes(2);
  });

  it('os atalhos não valem com o foco num campo de texto', () => {
    mockFiles();
    const onSkip = vi.fn();
    const { container } = openInQueue({ position: '1 de 2', onDecided: vi.fn(), onSkip });
    fireEvent.keyDown(container.firstElementChild!, { key: 'r' });
    const field = screen.getByRole('textbox', { name: 'Motivo da recusa' });
    fireEvent.keyDown(field, { key: 's' });
    fireEvent.keyDown(field, { key: 'a' });
    expect(onSkip).not.toHaveBeenCalled();
    expect(screen.getAllByRole('dialog')).toHaveLength(1);
  });

  it('entrega a retirada à fila', async () => {
    mockFiles();
    vi.mocked(withdrawReview).mockResolvedValue({ ok: true });
    const onWithdrawn = vi.fn();
    openInQueue({ position: '1 de 2', onDecided: vi.fn(), onWithdrawn }, entry({ review: { status: 'conferida', sha256: 'h1' } }));
    fireEvent.click(screen.getByRole('button', { name: 'Retirar conferência' }));
    fireEvent.input(screen.getByRole('textbox', { name: 'Motivo da retirada' }), { target: { value: 'engano' } });
    fireEvent.click(within(screen.getByRole('dialog', { name: 'Retirar a decisão' })).getByRole('button', { name: 'Retirar' }));
    await waitFor(() => expect(onWithdrawn).toHaveBeenCalledTimes(1));
  });
});

describe('teclas nos botões', () => {
  it('as teclas somem em 400 px', () => {
    expect(blockOf(actionsCss, '.actions .key', '(max-width: 760px)').display).toBe('none');
    expect(blockOf(actionsCss, '.actions .key').display).toBeUndefined();
  });
});
