import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ExpectedChecklist } from './expected-checklist';

afterEach(cleanup);

const ITEMS = ['A tela abre.', 'O título aparece.', 'Nada fica em branco.'];

describe('ExpectedChecklist', () => {
  it('lista cada item numerado com os três botões', () => {
    render(<ExpectedChecklist items={ITEMS} marks={{}} editable onMark={() => undefined} />);
    const list = screen.getByRole('list', { name: 'Deve acontecer' });
    expect(within(list).getAllByRole('listitem')).toHaveLength(3);
    expect(screen.getByText('1. A tela abre.').textContent).toBe('1. A tela abre.');
    for (const name of ['Ok', 'Falhou', 'Não se aplica']) expect(screen.getAllByRole('button', { name })).toHaveLength(3);
  });

  it('marcar um botão avisa o número do item e o valor', async () => {
    const onMark = vi.fn();
    const { rerender } = render(<ExpectedChecklist items={ITEMS} marks={{}} editable onMark={onMark} />);
    await userEvent.click(screen.getAllByRole('button', { name: 'Falhou' })[2]);
    expect(onMark).toHaveBeenCalledWith('3', 'fail');
    rerender(<ExpectedChecklist items={ITEMS} marks={{ 3: 'fail' }} editable onMark={onMark} />);
    await userEvent.click(screen.getAllByRole('button', { name: 'Falhou' })[2]);
    expect(onMark).toHaveBeenLastCalledWith('3', null);
  });

  it('sem edição mostra lista numerada sem botões', () => {
    render(<ExpectedChecklist items={ITEMS} marks={{}} editable={false} onMark={() => undefined} />);
    expect(screen.queryByRole('button')).toBeNull();
    expect(screen.getByRole('list', { name: 'Deve acontecer' })).toHaveProperty('textContent', expect.stringContaining('2. O título aparece.'));
  });

  it('formata o código no texto do item', () => {
    for (const editable of [true, false]) {
      render(<ExpectedChecklist items={['Tocar em `Cadastro`.']} prefix="B" label="Casos de borda" marks={{}} editable={editable} onMark={() => undefined} />);
      const list = screen.getByRole('list', { name: 'Casos de borda' });
      expect(list.textContent).toContain('B1. Tocar em Cadastro.');
      expect(list.querySelector('code')?.textContent).toBe('Cadastro');
      cleanup();
    }
  });
});
