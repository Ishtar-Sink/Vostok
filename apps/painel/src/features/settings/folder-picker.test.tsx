import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/preact';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import type { FolderListing } from '../../shared/api';
import { FolderPicker } from './folder-picker';

beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function showModal() {
    this.setAttribute('open', '');
  };
  HTMLDialogElement.prototype.close = function close() {
    this.removeAttribute('open');
  };
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const FOLDERS: Record<string, FolderListing> = {
  '': { caminho: 'vostok', pai: '', harness: 'vostok', pastas: ['config', 'work'], arquivos: ['AGENTS.md'] },
  'vostok/work': { caminho: 'vostok/work', pai: 'vostok', harness: 'vostok', pastas: ['docs'], arquivos: [] },
  vostok: { caminho: 'vostok', pai: '', harness: 'vostok', pastas: ['config', 'work'], arquivos: ['AGENTS.md'] },
  '.': { caminho: '', pai: null, harness: 'vostok', pastas: ['docs', 'vostok'], arquivos: ['README.md'] },
  docs: { caminho: 'docs', pai: '', harness: 'vostok', pastas: [], arquivos: [] },
  vazia: { caminho: 'vazia', pai: '', harness: 'vostok', pastas: [], arquivos: [] },
};

function stubFolders(table: Record<string, FolderListing | { erro: string; status: number }> = FOLDERS) {
  const fake = vi.fn((url: string) => {
    const key = decodeURIComponent(url.split('caminho=')[1] ?? '');
    const found = table[key];
    if (!found) return Promise.resolve(new Response(JSON.stringify({ erro: 'caminho fora da raiz do projeto' }), { status: 400 }));
    if ('erro' in found) return Promise.resolve(new Response(JSON.stringify({ erro: found.erro }), { status: found.status }));
    return Promise.resolve(new Response(JSON.stringify(found), { status: 200 }));
  });
  vi.stubGlobal('fetch', fake);
  return fake;
}

const open = (props: Partial<Parameters<typeof FolderPicker>[0]> = {}) =>
  render(<FolderPicker open target="pasta" title="Escolher pasta" onChoose={() => undefined} onClose={() => undefined} {...props} />);
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }));

describe('FolderPicker', () => {
  it('abre na pasta do harness', async () => {
    const fake = stubFolders();
    open();
    await screen.findByRole('button', { name: 'Abrir a pasta config' });
    expect(fake.mock.calls[0]![0]).toBe('/api/pastas?caminho=');
    expect(screen.getByText('vostok')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Abrir a pasta work' })).toBeTruthy();
  });

  it('entra numa pasta e volta para a de cima', async () => {
    const fake = stubFolders();
    open();
    await screen.findByRole('button', { name: 'Abrir a pasta work' });
    click('Abrir a pasta work');
    await screen.findByRole('button', { name: 'Abrir a pasta docs' });
    expect(fake.mock.calls[1]![0]).toBe('/api/pastas?caminho=vostok%2Fwork');
    click('Pasta acima');
    await screen.findByRole('button', { name: 'Abrir a pasta config' });
    click('Pasta acima');
    await screen.findByRole('button', { name: 'Abrir a pasta vostok' });
    expect(fake.mock.calls[3]![0]).toBe('/api/pastas?caminho=.');
    expect(screen.getByText('raiz do projeto')).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Pasta acima' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('escolhe a pasta atual no modo pasta', async () => {
    const onChoose = vi.fn();
    stubFolders();
    open({ onChoose });
    await screen.findByRole('button', { name: 'Abrir a pasta work' });
    click('Abrir a pasta work');
    await screen.findByRole('button', { name: 'Abrir a pasta docs' });
    click('Escolher esta pasta');
    expect(onChoose).toHaveBeenCalledWith('vostok/work', 'vostok');
    expect(screen.queryByText('AGENTS.md')).toBeNull();
  });

  it('escolhe um arquivo no modo arquivo', async () => {
    const onChoose = vi.fn();
    stubFolders();
    open({ target: 'arquivo', title: 'Escolher arquivo', onChoose });
    await screen.findByRole('button', { name: 'Escolher o arquivo AGENTS.md' });
    expect(screen.queryByRole('button', { name: 'Escolher esta pasta' })).toBeNull();
    click('Escolher o arquivo AGENTS.md');
    expect(onChoose).toHaveBeenCalledWith('vostok/AGENTS.md', 'vostok');
  });

  it('recusa da CLI mostra o motivo e mantém a última pasta', async () => {
    stubFolders({ ...FOLDERS, 'vostok/work': { erro: 'caminho fora da raiz do projeto', status: 400 } });
    open();
    await screen.findByRole('button', { name: 'Abrir a pasta work' });
    click('Abrir a pasta work');
    expect((await screen.findByRole('alert')).textContent).toBe('caminho fora da raiz do projeto');
    expect(screen.getByRole('button', { name: 'Abrir a pasta config' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Abrir a pasta work' })).toBeTruthy();
  });

  it('mostra o carregando e a pasta vazia', async () => {
    stubFolders({ ...FOLDERS, '': FOLDERS.vazia! });
    open();
    expect(screen.getByRole('status').textContent).toBe('Carregando a pasta…');
    await screen.findByText('Pasta vazia.');
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('Cancelar e Esc fecham sem escolher', async () => {
    const onClose = vi.fn();
    const onChoose = vi.fn();
    stubFolders();
    open({ onClose, onChoose });
    await screen.findByRole('button', { name: 'Abrir a pasta work' });
    click('Cancelar');
    fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(2));
    expect(onChoose).not.toHaveBeenCalled();
  });
});
