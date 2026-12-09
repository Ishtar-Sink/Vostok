import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Button } from './button';
import css from './button.module.css?raw';

afterEach(cleanup);

describe('Button', () => {
  it('é um botão que não envia formulário', () => {
    render(<Button>Aprovar</Button>);
    expect(screen.getByRole('button', { name: 'Aprovar' }).getAttribute('type')).toBe('button');
  });

  it('chama onClick com o clique e com Enter', async () => {
    const user = userEvent.setup();
    const onClick = vi.fn();
    render(<Button onClick={onClick}>Aprovar</Button>);
    const botao = screen.getByRole('button', { name: 'Aprovar' });
    await user.click(botao);
    botao.focus();
    await user.keyboard('{Enter}');
    expect(onClick).toHaveBeenCalledTimes(2);
  });

  it('carregando fica desabilitado, anuncia ocupado e mostra o indicador', () => {
    render(<Button loading>Aprovar</Button>);
    const botao = screen.getByRole('button') as HTMLButtonElement;
    expect(botao.disabled).toBe(true);
    expect(botao.getAttribute('aria-busy')).toBe('true');
    expect(botao.querySelector('[data-button-spinner]')).not.toBeNull();
  });

  it('size lg usa a classe lg e md não', () => {
    render(
      <>
        <Button size="lg">Grande</Button>
        <Button>Padrão</Button>
      </>,
    );
    expect(screen.getByRole('button', { name: 'Grande' }).className).toMatch(/lg/);
    expect(screen.getByRole('button', { name: 'Padrão' }).className).not.toMatch(/lg/);
  });

  it('block usa a classe block', () => {
    render(<Button block>Largo</Button>);
    expect(screen.getByRole('button', { name: 'Largo' }).className).toMatch(/block/);
  });

  it('icon aparece escondido do leitor de tela', () => {
    render(<Button icon={<svg data-testid="ico" />}>Salvar</Button>);
    expect(screen.getByTestId('ico').parentElement?.getAttribute('aria-hidden')).toBe('true');
    expect(screen.getByRole('button', { name: 'Salvar' })).toBeTruthy();
  });

  it('carregando troca o ícone pelo indicador', () => {
    const { container } = render(
      <Button loading icon={<svg />}>
        Salvar
      </Button>,
    );
    expect(container.querySelector('[data-button-icon]')).toBeNull();
  });

  it('a variação danger tem classe e cor própria', () => {
    render(<Button variant="danger">Apagar</Button>);
    expect(screen.getByRole('button', { name: 'Apagar' }).className).toMatch(/danger/);
    expect(css).toMatch(/\.danger\s*\{[^}]*var\(--danger/);
  });

  it('tint só vale na variação muted', () => {
    render(
      <>
        <Button variant="muted" tint="red">
          Mudo
        </Button>
        <Button tint="red">Comum</Button>
      </>,
    );
    expect(screen.getByRole('button', { name: 'Mudo' }).style.getPropertyValue('--button-tint')).toBe('red');
    expect(screen.getByRole('button', { name: 'Comum' }).style.getPropertyValue('--button-tint')).toBe('');
  });

  it('o peso vem do token', () => {
    expect(css).toContain('var(--font-weight-semibold, 600)');
  });

  it('não tem violação de acessibilidade', async () => {
    const { container } = render(
      <main>
        <Button variant="danger" icon={<svg aria-hidden="true" />}>
          Apagar
        </Button>
      </main>,
    );
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
