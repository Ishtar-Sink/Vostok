import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { TextField } from '../../ui/text-field/text-field';
import { SettingsSearchField } from './settings-search-field';

afterEach(cleanup);

const box = () => screen.getByRole('searchbox', { name: 'Buscar configuração' });

describe('SettingsSearchField', () => {
  it('mostra a lupa, a dica da tecla / e o nome acessível da busca', () => {
    const { container } = render(<SettingsSearchField value="" onChange={() => {}} compact={false} />);
    expect(box()).toBeTruthy();
    expect(container.querySelector('kbd')?.textContent).toBe('/');
    expect(container.querySelector('[role="search"]')).not.toBeNull();
    expect(container.querySelector('svg')).not.toBeNull();
  });

  it('a tecla / fora de um campo leva o foco à busca', async () => {
    render(<SettingsSearchField value="" onChange={() => {}} compact={false} />);
    await userEvent.keyboard('/');
    expect(document.activeElement).toBe(box());
  });

  it('a tecla / dentro de um campo de texto digita o caractere e não leva o foco à busca', async () => {
    render(
      <>
        <SettingsSearchField value="" onChange={() => {}} compact={false} />
        <TextField label="Nome" />
      </>,
    );
    const other = screen.getByLabelText('Nome') as HTMLInputElement;
    other.focus();
    await userEvent.keyboard('/');
    expect(other.value).toBe('/');
    expect(document.activeElement).not.toBe(box());
  });

  it('a tecla / com Ctrl, Alt ou Meta não leva o foco', async () => {
    render(<SettingsSearchField value="" onChange={() => {}} compact={false} />);
    await userEvent.keyboard('{Control>}/{/Control}');
    expect(document.activeElement).toBe(document.body);
  });

  it('Esc limpa a busca e mantém o foco no campo', async () => {
    const onChange = vi.fn();
    render(<SettingsSearchField value="porta" onChange={onChange} compact={false} />);
    box().focus();
    await userEvent.keyboard('{Escape}');
    expect(onChange).toHaveBeenCalledWith('');
    expect(document.activeElement).toBe(box());
  });

  it('com texto, troca a dica pelo botão de apagar o texto da busca', async () => {
    const onChange = vi.fn();
    const { container, rerender } = render(<SettingsSearchField value="" onChange={onChange} compact={false} />);
    expect(container.querySelector('kbd')).not.toBeNull();
    rerender(<SettingsSearchField value="porta" onChange={onChange} compact={false} />);
    expect(container.querySelector('kbd')).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Apagar o texto da busca' }));
    expect(onChange).toHaveBeenCalledWith('');
  });

  it('em tela compacta o texto de exemplo é Buscar: nome, chave ou descrição', () => {
    const { container, rerender } = render(<SettingsSearchField value="" onChange={() => {}} compact />);
    expect(box().getAttribute('placeholder')).toBe('Buscar: nome, chave ou descrição');
    expect(container.querySelector('kbd')).toBeNull();
    rerender(<SettingsSearchField value="" onChange={() => {}} compact={false} />);
    expect(box().getAttribute('placeholder')).toBe('Buscar configuração: nome, chave ou descrição');
  });
});
