import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ReviewChecklist } from './review-checklist';
import type { ReviewItem } from './review-checklist.types';

afterEach(cleanup);

const items: ReviewItem[] = [
  { id: 'c1', text: 'Gravou o aceite', value: 'ok' },
  { id: 'c2', text: 'Mostrou o erro', value: null },
  { id: 'c3', text: 'Manteve o log', value: 'fail', source: 'máquina', locked: true },
];

function group(name: string) {
  return screen.getByRole('group', { name });
}

describe('ReviewChecklist', () => {
  it('lista um grupo nomeado pelo texto de cada item', () => {
    render(<ReviewChecklist label="Deve acontecer" items={items} onChange={() => undefined} />);
    const list = screen.getByRole('list', { name: 'Deve acontecer' });
    expect(within(list).getAllByRole('listitem')).toHaveLength(3);
    for (const text of ['Gravou o aceite', 'Mostrou o erro', 'Manteve o log']) {
      const buttons = within(group(text)).getAllByRole('button');
      expect(buttons.map((button) => button.textContent)).toEqual(['Ok', 'Falhou', 'N/A']);
    }
  });

  it('marca como pressionado só o botão do valor', () => {
    render(<ReviewChecklist label="Deve acontecer" items={items} onChange={() => undefined} />);
    const pressed = (name: string) =>
      within(group(name))
        .getAllByRole('button')
        .map((button) => button.getAttribute('aria-pressed'));
    expect(pressed('Gravou o aceite')).toEqual(['true', 'false', 'false']);
    expect(pressed('Mostrou o erro')).toEqual(['false', 'false', 'false']);
  });

  it('chama onChange com o valor e com null ao repetir o clique', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<ReviewChecklist label="Deve acontecer" items={items} onChange={onChange} />);
    await user.click(within(group('Mostrou o erro')).getByRole('button', { name: 'Falhou' }));
    expect(onChange).toHaveBeenLastCalledWith('c2', 'fail');
    await user.click(within(group('Gravou o aceite')).getByRole('button', { name: 'Ok' }));
    expect(onChange).toHaveBeenLastCalledWith('c1', null);
  });

  it('escolhe pelo teclado com Enter e Espaço', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<ReviewChecklist label="Deve acontecer" items={items.slice(1, 2)} onChange={onChange} />);
    await user.tab();
    await user.tab();
    expect(document.activeElement).toBe(within(group('Mostrou o erro')).getByRole('button', { name: 'Falhou' }));
    await user.keyboard('{Enter}');
    expect(onChange).toHaveBeenLastCalledWith('c2', 'fail');
    await user.tab();
    await user.keyboard(' ');
    expect(onChange).toHaveBeenLastCalledWith('c2', 'na');
    expect(onChange).toHaveBeenCalledTimes(2);
  });

  it('usa os rótulos personalizados', () => {
    render(
      <ReviewChecklist
        label="Deve acontecer"
        items={items.slice(0, 1)}
        onChange={() => undefined}
        labels={{ ok: 'Passou', fail: 'Reprovou', na: 'Não se aplica' }}
      />,
    );
    const names = within(group('Gravou o aceite'))
      .getAllByRole('button')
      .map((button) => button.textContent);
    expect(names).toEqual(['Passou', 'Reprovou', 'Não se aplica']);
    expect(screen.queryByRole('button', { name: 'Falhou' })).toBeNull();
  });

  it('trava os botões do item locked e mostra a origem', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<ReviewChecklist label="Deve acontecer" items={items} onChange={onChange} />);
    const locked = within(group('Manteve o log')).getAllByRole('button') as HTMLButtonElement[];
    expect(locked.every((button) => button.disabled)).toBe(true);
    await user.click(locked[0] as HTMLButtonElement);
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByText('máquina')).toBeTruthy();
    const free = within(group('Gravou o aceite')).getAllByRole('button') as HTMLButtonElement[];
    expect(free.some((button) => button.disabled)).toBe(false);
  });

  it('aplica o tom de cada valor ao botão pressionado', () => {
    render(
      <ReviewChecklist
        label="Deve acontecer"
        items={[...items, { id: 'c4', text: 'Ignorou o extra', value: 'na' }]}
        onChange={() => undefined}
      />,
    );
    expect(within(group('Gravou o aceite')).getByRole('button', { name: 'Ok' }).className).toMatch(/toneSuccess/);
    expect(within(group('Manteve o log')).getByRole('button', { name: 'Falhou' }).className).toMatch(/toneDanger/);
    expect(within(group('Ignorou o extra')).getByRole('button', { name: 'N/A' }).className).toMatch(/toneNeutral/);
  });

  it('não tem violações de axe com item travado', async () => {
    const { container } = render(<ReviewChecklist label="Deve acontecer" items={items} onChange={() => undefined} />);
    const results = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(results.violations).toEqual([]);
  });

  it('mostra Bloqueado só quando pedido e a nota abaixo dos botões', async () => {
    const onChange = vi.fn();
    const first = { ...(items[1] as ReviewItem), extra: <p>Nota do item</p> };
    const { rerender } = render(<ReviewChecklist label="Deve acontecer" items={[first]} onChange={onChange} />);
    expect(screen.queryByRole('button', { name: 'Bloqueado' })).toBeNull();
    expect(group('Mostrou o erro').nextElementSibling?.textContent).toBe('Nota do item');
    rerender(<ReviewChecklist label="Deve acontecer" items={[first]} onChange={onChange} blockable />);
    await userEvent.click(within(group('Mostrou o erro')).getByRole('button', { name: 'Bloqueado' }));
    expect(onChange).toHaveBeenLastCalledWith('c2', 'blocked');
    rerender(<ReviewChecklist label="Deve acontecer" items={[{ ...first, value: 'blocked' }]} onChange={onChange} blockable />);
    const pressed = within(group('Mostrou o erro')).getByRole('button', { name: 'Bloqueado' });
    expect(pressed.getAttribute('aria-pressed')).toBe('true');
    expect(pressed.className).toMatch(/toneWarning/);
  });
});
