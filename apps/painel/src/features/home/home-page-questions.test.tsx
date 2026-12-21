import { cleanup, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { OpenSpec } from '../../shared/api';
import type { QuestionScope } from '../questions/questions-scopes';
import { HomePage } from './home-page';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });

const spec = (id: string, status: string): OpenSpec => ({
  meta: { id, title: `Spec ${id}`, status, type: 'feature', author: '', created_at: '', updated_at: '', refined_at: '', approved_at: '', adjustments: '' },
  plan: false,
  plan_outdated: false,
  tasks: [],
});

const SPEC_SCOPE: QuestionScope = { escopo: 'SPEC-001', titulo: 'Painel novo', abertas: 4 };

function stub(specs: OpenSpec[], scopes: () => Response) {
  const fetchMock = vi.fn((url: string) =>
    Promise.resolve(url === '/api/perguntas' ? scopes() : json({ project: 'proj', specs, archived: [] })),
  );
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

const scopesCalls = (fetchMock: ReturnType<typeof stub>) => fetchMock.mock.calls.filter(([url]) => url === '/api/perguntas');

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  history.replaceState(null, '', '/');
});

describe('HomePage com perguntas em aberto', () => {
  it('a linha Responder mostra o ID, o título e 4 perguntas e leva ao formulário', async () => {
    stub([], () => json({ escopos: [SPEC_SCOPE] }));
    render(<HomePage version={0} />);
    const region = await screen.findByRole('region', { name: /^Aprovações/ });
    const link = await within(region).findByRole('link', { name: /Responder/ });
    expect(link.getAttribute('href')).toBe('/refinar/SPEC-001');
    for (const text of ['SPEC-001', 'Painel novo', '4 perguntas']) expect(link.textContent).toContain(text);
  });

  it('uma pergunta usa o singular', async () => {
    stub([], () => json({ escopos: [{ ...SPEC_SCOPE, abertas: 1 }] }));
    render(<HomePage version={0} />);
    await screen.findByText('1 pergunta');
    expect(screen.queryByText('1 perguntas')).toBeNull();
  });

  it('o escopo de projeto aparece com o ID PRJ-001', async () => {
    stub([], () => json({ escopos: [{ escopo: 'PRJ-001', titulo: 'Loja', abertas: 1 }] }));
    render(<HomePage version={0} />);
    const link = await screen.findByRole('link', { name: /Responder/ });
    expect(link.getAttribute('href')).toBe('/refinar/PRJ-001');
    expect(link.textContent).toContain('PRJ-001');
  });

  it('a linha aparece mesmo sem outra pendência', async () => {
    stub([], () => json({ escopos: [SPEC_SCOPE] }));
    render(<HomePage version={0} />);
    await screen.findByRole('link', { name: /Responder/ });
    expect(screen.queryByText('Sem pendências')).toBeNull();
  });

  it('se a leitura das perguntas falha o Início mostra o resto', async () => {
    stub([spec('SPEC-002', 'refined')], () => json('disco', 500));
    render(<HomePage version={0} />);
    expect(await screen.findByRole('link', { name: /Aprovar spec/ })).toBeTruthy();
    expect(screen.queryByRole('link', { name: /Responder/ })).toBeNull();
  });

  it('lê as perguntas de novo a cada version', async () => {
    let scopes = [SPEC_SCOPE];
    const fetchMock = stub([], () => json({ escopos: scopes }));
    const { rerender } = render(<HomePage version={0} />);
    await screen.findByText('4 perguntas');
    scopes = [{ ...SPEC_SCOPE, abertas: 2 }];
    rerender(<HomePage version={1} />);
    await waitFor(() => expect(scopesCalls(fetchMock)).toHaveLength(2));
    expect(await screen.findByText('2 perguntas')).toBeTruthy();
  });
});
