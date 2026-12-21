import type { Overview } from '../../shared/api';
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { DEFAULT_WORK_PARAMS, type WorkParams } from '../../shared/work-address';
import { overview, projects } from './work-ondas-fixture';
import { WorkPage } from './work-page';

const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
function mockFetch(handler: (url: string) => Response | Promise<Response>) {
  vi.stubGlobal('fetch', vi.fn((url: string) => Promise.resolve(handler(url))));
}
const serve = (data: Overview = overview, list = projects) => mockFetch((url) => (url.includes('/api/visao') ? json(data) : json({ projects: list })));
const show = (over: Partial<WorkParams> = {}) => render(<WorkPage params={{ ...DEFAULT_WORK_PARAMS, ...over }} version={0} />);
const rowOf = (text: string) => screen.getAllByText(text)[0].closest('tr') as HTMLElement;
const waveTitles = () => screen.getAllByText(/^(Onda \d+|Sem onda)$/).map((item) => item.textContent);

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  history.replaceState(null, '', '/');
});

describe('Trabalho com ondas na tela', () => {
  it('CT-05: Todas mostra as ondas em ordem em cada projeto com onda e Sem onda por último', async () => {
    serve();
    show({ state: 'todas' });
    await screen.findByText('Loja virtual');
    expect(waveTitles()).toEqual(['Onda 1', 'Onda 2', 'Onda 3', 'Onda 10', 'Sem onda', 'Onda 2']);
  });

  it('CT-06: Em andamento mostra 2 de 5 specs na Onda 2 com as três specs por fazer dentro', async () => {
    serve();
    show();
    await screen.findByText('2 de 5 specs');
    expect(within(rowOf('Onda 2')).getByText('2 de 5 specs')).toBeTruthy();
    for (const id of ['SPEC-007', 'SPEC-008', 'SPEC-009']) expect(screen.getByText(id)).toBeTruthy();
    expect(screen.queryByText('SPEC-004')).toBeNull();
    expect(screen.getByText('3 de 3 specs')).toBeTruthy();
  });

  it('CT-07: a onda pronta começa fechada e abre, e a onda por fazer começa aberta e fecha', async () => {
    serve();
    show({ state: 'todas' });
    await screen.findByText('Onda 1');
    expect(screen.queryByText('SPEC-001')).toBeNull();
    expect(screen.getByText('SPEC-010')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Abrir os filhos de Onda 1' }));
    expect(screen.getByText('SPEC-001')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Fechar os filhos de Onda 3' }));
    expect(screen.queryByText('SPEC-010')).toBeNull();
  });

  it('CB-10: Em andamento não mostra a Onda 10, que só tem arquivada, e Todas mostra', async () => {
    serve();
    show();
    await screen.findByText('Onda 3');
    expect(screen.queryByText('Onda 10')).toBeNull();
    cleanup();
    show({ state: 'todas' });
    expect(await screen.findByText('Onda 10')).toBeTruthy();
  });

  it('RF-08: a linha de onda não tem selo, pendência nem Abrir, e a spec dela fica um nível abaixo', async () => {
    serve();
    show();
    await screen.findByText('Onda 3');
    const wave = rowOf('Onda 3');
    expect(within(wave).queryByRole('link')).toBeNull();
    expect(within(wave).queryByText('Em andamento')).toBeNull();
    expect(within(wave).getByText('0 de 2 specs')).toBeTruthy();
    const depthOf = (tr: HTMLElement) => tr.querySelector<HTMLElement>('[style*="--depth"]')?.style.getPropertyValue('--depth');
    expect(depthOf(wave)).toBe('1');
    expect(depthOf(rowOf('SPEC-010'))).toBe('2');
  });

  it('FA-03: o projeto sem onda e a Lista e o Quadro não ganham linhas de onda', async () => {
    serve();
    show({ state: 'todas', view: 'lista' });
    await screen.findByText('SPEC-007');
    expect(screen.queryByText('Onda 2')).toBeNull();
    cleanup();
    show({ state: 'todas', view: 'quadro' });
    await screen.findByText('SPEC-007');
    expect(screen.queryByText('Onda 2')).toBeNull();
    cleanup();
    show({ state: 'todas' });
    await screen.findByText('Blog');
    expect(within(rowOf('Blog')).getByText('0 de 2 specs')).toBeTruthy();
    expect(screen.getByText('SPEC-015')).toBeTruthy();
  });
});
