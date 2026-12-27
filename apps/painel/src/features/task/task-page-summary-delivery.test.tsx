import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { TaskPage } from './task-page';

const json = (body: unknown) => new Response(JSON.stringify(body), { status: 200 });
const state = { id: 'TASK-02', title: 'Copiar o aviso', description: 'Descrição', status: 'done', wave: '1', profile: 'padrao', persona: 'dev', model: 'm', depends_on: '', covers: 'RF-01', approved_at: '', attempts: '0', tests_result: '', regression_result: '', evidence_result: '' };
const specDetail = { meta: { id: 'SPEC-001', title: 'Spec', status: 'planned' }, path: 'p', plan: true, markdown: '# S\n', tasks: [] };
const agentFiles = { criterios: '## C\n- [ ] item', execucao: '## E\nPassos.', verificacao: '## V\nComandos.', registro: '## R\nLinhas.' };
const documents = { executivo: '## Resumo\nTexto executivo.', tecnico: '## T\nTexto técnico.' };
const DELIVERY = '## O que foi executado\n\nO aviso ganhou um botão.\n\n## Problemas encontrados\n\nNenhum.\n\n## Como interpretar as evidências\n\nO log mostra a cópia.\n';
const COPY_LABEL = 'Copiar o texto de entrega';

async function openTask(files: Record<string, string>, search = '') {
  history.replaceState(null, '', `/tarefas/SPEC-001/TASK-02${search}`);
  const task = { spec: 'SPEC-001', state, files: { ...agentFiles, ...documents, ...files }, evidence: [], manual_evidence: [] };
  vi.stubGlobal('fetch', vi.fn((url: string) => Promise.resolve(json(url.startsWith('/api/tarefas') ? task : specDetail))));
  render(<TaskPage spec="SPEC-001" task="TASK-02" version={0} />);
  await screen.findByRole('tablist', { name: 'Abas da tarefa' });
}

const headings = (level: number) => screen.getAllByRole('heading', { level }).map((heading) => heading.textContent);
const tab = (name: RegExp) => screen.queryByRole('tab', { name });
const openDelivery = () => fireEvent.click(screen.getByRole('tab', { name: 'Entrega' }));

beforeAll(() => {
  globalThis.IntersectionObserver = class { observe() {} disconnect() {} unobserve() {} takeRecords() { return []; } } as never;
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); history.replaceState(null, '', '/'); });

describe('summary and delivery tabs', () => {
  it('keeps the executive, technical and criteria sections', async () => {
    await openTask({ entrega: DELIVERY });
    expect(headings(2)).toEqual(['Resumo executivo', 'Detalhes técnicos', 'Critérios de conclusão']);
    const shown = screen.getByRole('tabpanel', { name: /^Resumo/ }).textContent;
    expect(shown).toContain('Texto executivo.');
    expect(shown).toContain('Texto técnico.');
  });

  it('shows the delivery text in its own tab', async () => {
    await openTask({ entrega: DELIVERY });
    const labels = screen.getAllByRole('tab').map((item) => item.textContent);
    expect(labels.slice(0, 3)).toEqual(['Resumo1', 'Entrega', 'Evidências']);
    openDelivery();
    expect(headings(2)).toEqual(['Texto de entrega']);
    expect(headings(3)).toEqual(['O que foi executado', 'Problemas encontrados', 'Como interpretar as evidências']);
    expect(screen.getByText('O aviso ganhou um botão.')).toBeTruthy();
  });

  it('copies the whole delivery text', async () => {
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal('navigator', { clipboard: { writeText } });
    await openTask({ entrega: DELIVERY });
    openDelivery();
    fireEvent.click(screen.getByRole('button', { name: COPY_LABEL }));
    expect(writeText).toHaveBeenCalledWith(DELIVERY);
    expect(await screen.findByText('Copiado')).toBeTruthy();
  });

  it('hides the delivery tab without the text', async () => {
    for (const files of [{}, { entrega: '' }, { entrega: ' \n' }]) {
      await openTask(files as Record<string, string>, '?aba=entrega');
      expect(tab(/^Entrega/)).toBeNull();
      expect(tab(/^Resumo/)?.getAttribute('aria-selected')).toBe('true');
      cleanup();
    }
  });

  it('opens the delivery tab from the address', async () => {
    await openTask({ entrega: DELIVERY }, '?aba=entrega');
    expect(tab(/^Entrega/)?.getAttribute('aria-selected')).toBe('true');
    expect(headings(2)).toEqual(['Texto de entrega']);
  });
});
