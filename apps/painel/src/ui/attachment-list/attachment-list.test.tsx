import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { AttachmentList } from './attachment-list';
import type { AttachmentItem } from './attachment-list.types';

afterEach(cleanup);

const items: AttachmentItem[] = [
  { id: 'ata-id', name: 'ata.png', kind: 'image', url: '/ata.png', size: 1536 },
  { id: 'saida-id', name: 'saida.txt', kind: 'text', size: 500 },
  { id: 'tela-id', name: 'tela.webm', kind: 'video', size: 2097152 },
];

describe('AttachmentList', () => {
  it('lista um item por anexo com o nome e o tamanho legível', () => {
    render(<AttachmentList label="Anexos" items={items} />);
    const list = screen.getByRole('list', { name: 'Anexos' });
    expect(within(list).getAllByRole('listitem')).toHaveLength(3);
    expect(screen.getByText('ata.png')).toBeTruthy();
    expect(screen.getByText('1,5 KB')).toBeTruthy();
    expect(screen.getByText('500 B')).toBeTruthy();
    expect(screen.getByText('2 MB')).toBeTruthy();
  });

  it('mostra a miniatura só da imagem com url', () => {
    const { container } = render(
      <AttachmentList label="Anexos" items={[...items, { id: 'sem-url', name: 'sem.png', kind: 'image' }]} />,
    );
    const images = container.querySelectorAll('img');
    expect(images).toHaveLength(1);
    expect(images[0]?.getAttribute('src')).toBe('/ata.png');
    expect(images[0]?.getAttribute('alt')).toBe('');
    const itemsEl = screen.getAllByRole('listitem');
    expect(itemsEl[1]?.querySelector('img')).toBeNull();
    expect(itemsEl[2]?.querySelector('img')).toBeNull();
    expect(itemsEl[3]?.querySelector('img')).toBeNull();
  });

  it('abre o anexo no clique e pelo teclado', async () => {
    const user = userEvent.setup();
    const onOpen = vi.fn();
    render(<AttachmentList label="Anexos" items={items} onOpen={onOpen} />);
    const open = screen.getByRole('button', { name: 'Abrir ata.png' });
    await user.click(open);
    expect(onOpen).toHaveBeenLastCalledWith('ata-id');
    (document.activeElement as HTMLElement).blur();
    await user.tab();
    expect(document.activeElement).toBe(open);
    await user.keyboard('{Enter}');
    expect(onOpen).toHaveBeenCalledTimes(2);
    expect(onOpen).toHaveBeenLastCalledWith('ata-id');
  });

  it('remove o anexo pelo botão e pelo teclado', async () => {
    const user = userEvent.setup();
    const onRemove = vi.fn();
    render(<AttachmentList label="Anexos" items={items} onRemove={onRemove} />);
    const remove = screen.getByRole('button', { name: 'Remover saida.txt' });
    await user.click(remove);
    expect(onRemove).toHaveBeenLastCalledWith('saida-id');
    remove.focus();
    await user.keyboard('{Enter}');
    expect(onRemove).toHaveBeenCalledTimes(2);
    expect(onRemove).toHaveBeenLastCalledWith('saida-id');
  });

  it('percorre os botões na ordem pelo teclado', async () => {
    const user = userEvent.setup();
    render(<AttachmentList label="Anexos" items={items.slice(0, 2)} onOpen={() => undefined} onRemove={() => undefined} />);
    const order: (string | null)[] = [];
    for (let step = 0; step < 4; step += 1) {
      await user.tab();
      order.push(document.activeElement?.getAttribute('aria-label') ?? null);
    }
    expect(order).toEqual(['Abrir ata.png', 'Remover ata.png', 'Abrir saida.txt', 'Remover saida.txt']);
  });

  it('sem onOpen e sem onRemove não há botões', () => {
    render(<AttachmentList label="Anexos" items={items} />);
    expect(screen.queryAllByRole('button')).toHaveLength(0);
    expect(screen.getByText('saida.txt')).toBeTruthy();
  });

  it('não renderiza nada sem anexos', () => {
    render(<AttachmentList label="Anexos" items={[]} />);
    expect(screen.queryByRole('list')).toBeNull();
  });

  it('não tem violações de axe com todos os tipos', async () => {
    const { container } = render(
      <AttachmentList
        label="Anexos"
        items={[...items, { id: 'x', name: 'dados.bin', kind: 'other', size: 10 }]}
        onOpen={() => undefined}
        onRemove={() => undefined}
      />,
    );
    const results = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations).toEqual([]);
  });
});
