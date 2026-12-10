import { cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { DocumentsPage } from './documents-page';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
const group = { meta: { id: 'SPEC-001', title: 'Primeira', status: 'archived', updated_at: '2026-01-03' }, docs: [{ name: 'executivo', path: 'd/executivo.html', size: 1 }, { name: 'tecnico', path: 'd/tecnico.html', size: 1 }, { name: 'evidencias', path: 'd/evidencias.html', size: 1 }] };
afterEach(() => { cleanup(); vi.unstubAllGlobals(); });

describe('DocumentsPage', () => {
  it('lists the archived specs with the three documents', async () => {
    vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(json([group]))));
    render(<DocumentsPage version={0} />);
    expect(await screen.findByText('Primeira')).toBeTruthy();
    for (const name of ['Executivo', 'Técnico', 'Evidências']) expect(screen.getByRole('link', { name })).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Executivo' }).querySelector('span')?.textContent).toBe('Executivo');
  });

  it('shows the empty state', async () => {
    vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(json([]))));
    render(<DocumentsPage version={0} />);
    expect(await screen.findByText('Nenhuma spec finalizada')).toBeTruthy();
  });

  it('shows the error state', async () => {
    vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(json({ erro: 'x' }, 500))));
    render(<DocumentsPage version={0} />);
    expect(await screen.findByText('Não foi possível ler os documentos')).toBeTruthy();
  });

  it('cada spec tem o chip Spec e o selo de status', async () => {
    vi.stubGlobal('fetch', vi.fn(() => Promise.resolve(json([group]))));
    render(<DocumentsPage version={0} />);
    const row = (await screen.findByText('Primeira')).closest('tr') as HTMLElement;
    expect(within(row).getByText('Spec')).toBeTruthy();
    expect(within(row).getByRole('link', { name: 'SPEC-001' }).getAttribute('href')).toBe('/specs/SPEC-001');
    expect(within(row).getByText('arquivada')).toBeTruthy();
  });
});
