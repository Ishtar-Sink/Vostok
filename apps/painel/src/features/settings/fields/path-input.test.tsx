import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/preact';
import { useState } from 'react';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import type { FolderListing, PathSpec } from '../../../shared/api';
import { PathInput } from './path-input';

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

function Harness({ spec, onChange }: { spec: PathSpec; onChange: (valor: string) => void }) {
  const [value, setValue] = useState('../docs');
  return <PathInput label="Documentos" value={value} spec={spec} onChange={(next) => { onChange(next); setValue(next); }} />;
}

const HARNESS: PathSpec = { base: 'harness', alvo: 'pasta' };
const click = (name: string) => fireEvent.click(screen.getByRole('button', { name }));

describe('PathInput', () => {
  it('digitar o caminho continua aceito', () => {
    const onChange = vi.fn();
    render(<Harness spec={HARNESS} onChange={onChange} />);
    fireEvent.input(screen.getByRole('textbox', { name: 'Documentos' }), { target: { value: 'docs/novos' } });
    expect(onChange).toHaveBeenCalledWith('docs/novos');
  });

  it('caminho pelo navegador fica relativo à pasta do harness', async () => {
    const onChange = vi.fn();
    stubFolders();
    render(<Harness spec={HARNESS} onChange={onChange} />);
    click('Procurar Documentos');
    await screen.findByRole('button', { name: 'Abrir a pasta work' });
    expect(screen.getByText('vostok')).toBeTruthy();
    click('Abrir a pasta work');
    await screen.findByRole('button', { name: 'Abrir a pasta docs' });
    click('Escolher esta pasta');
    expect(onChange).toHaveBeenCalledWith('work');
    expect(screen.queryByRole('dialog')).toBeNull();
    expect((screen.getByRole('textbox', { name: 'Documentos' }) as HTMLInputElement).value).toBe('work');
  });

  it('pasta fora do harness sobe com ..', async () => {
    const onChange = vi.fn();
    stubFolders();
    render(<Harness spec={HARNESS} onChange={onChange} />);
    click('Procurar Documentos');
    await screen.findByRole('button', { name: 'Abrir a pasta work' });
    click('Pasta acima');
    await screen.findByRole('button', { name: 'Abrir a pasta vostok' });
    click('Abrir a pasta docs');
    await waitFor(() => expect(document.querySelector('code')?.textContent).toBe('docs'));
    click('Escolher esta pasta');
    expect(onChange).toHaveBeenCalledWith('../docs');
  });

  it('arquivo da marca fica relativo à raiz do projeto', async () => {
    const onChange = vi.fn();
    stubFolders({
      '': { caminho: 'vostok', pai: '', harness: 'vostok', pastas: [], arquivos: ['logo.svg'] },
    });
    render(<Harness spec={{ base: 'projeto', alvo: 'arquivo' }} onChange={onChange} />);
    click('Procurar Documentos');
    await screen.findByRole('button', { name: 'Escolher o arquivo logo.svg' });
    click('Escolher o arquivo logo.svg');
    expect(onChange).toHaveBeenCalledWith('vostok/logo.svg');
  });
});
