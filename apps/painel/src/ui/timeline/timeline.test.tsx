import { cleanup, render, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { Timeline } from './timeline';

afterEach(cleanup);

const items = [
  { time: '10:30', title: 'Terceiro', description: 'Mais novo', tone: 'success' as const },
  { time: '10:10', title: 'Segundo', description: 'Meio' },
  { time: '09:50', title: 'Primeiro', description: 'Mais antigo', tone: 'danger' as const },
];

function titles() {
  return screen.getAllByRole('listitem').map((item) => item.querySelector('[data-part="title"]')?.textContent);
}

describe('Timeline', () => {
  it('lista ordenada com o nome de label', () => {
    render(<Timeline label="Atividade" items={items} />);
    const list = screen.getByRole('list', { name: 'Atividade' });
    expect(list.tagName).toBe('OL');
  });

  it('cada item mostra hora, título e descrição', () => {
    render(<Timeline label="Atividade" items={items} />);
    const first = screen.getAllByRole('listitem')[0];
    expect(within(first).getByText('10:30').tagName).toBe('TIME');
    expect(within(first).getByText('Terceiro')).toBeTruthy();
    expect(within(first).getByText('Mais novo')).toBeTruthy();
  });

  it('order newest mantém a ordem recebida e oldest inverte', () => {
    const { rerender } = render(<Timeline label="Atividade" items={items} />);
    expect(titles()).toEqual(['Terceiro', 'Segundo', 'Primeiro']);
    rerender(<Timeline label="Atividade" items={items} order="oldest" />);
    expect(titles()).toEqual(['Primeiro', 'Segundo', 'Terceiro']);
  });

  it('tone vira data-tone no marcador', () => {
    const { container } = render(<Timeline label="Atividade" items={items} />);
    const dots = Array.from(container.querySelectorAll('[data-part="dot"]'));
    expect(dots.map((dot) => dot.getAttribute('data-tone'))).toEqual(['success', 'neutral', 'danger']);
  });

  it('icon e adornment aparecem quando informados', () => {
    const rich = [{ time: '10:30', title: 'Com extras', icon: <svg data-testid="icone" />, adornment: <button type="button">Ver</button> }];
    render(<Timeline label="Atividade" items={rich} />);
    expect(screen.getByTestId('icone')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Ver' })).toBeTruthy();
  });

  it('o último item não desenha a linha de ligação', () => {
    render(<Timeline label="Atividade" items={items} />);
    const entries = screen.getAllByRole('listitem');
    expect(entries.map((entry) => entry.hasAttribute('data-last'))).toEqual([false, false, true]);
  });

  it('lista vazia renderiza a lista sem itens', () => {
    render(<Timeline label="Atividade" items={[]} />);
    expect(screen.getByRole('list', { name: 'Atividade' })).toBeTruthy();
    expect(screen.queryAllByRole('listitem')).toHaveLength(0);
  });

  it('sem violação de axe', async () => {
    const { container } = render(<Timeline label="Atividade" items={items} />);
    expect((await axe.run(container)).violations).toEqual([]);
  });
});
