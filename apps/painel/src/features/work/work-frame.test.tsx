import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { WorkFrame } from './work-frame';

afterEach(cleanup);

describe('WorkFrame', () => {
  it('a moldura tem o título, a frase e o botão principal', () => {
    render(<WorkFrame view="arvore" state="ativas" onStateChange={vi.fn()}>x</WorkFrame>);
    expect(screen.getByRole('heading', { level: 1, name: 'Trabalho' })).toBeTruthy();
    expect(screen.getByText('A hierarquia inteira numa árvore só: projeto › spec › tarefa.')).toBeTruthy();
    expect(screen.getByRole('button', { name: /Nova tarefa/ })).toBeTruthy();
  });

  it('a troca de vista é um grupo de links com a vista atual marcada', () => {
    render(<WorkFrame view="lista" state="ativas" onStateChange={vi.fn()}>x</WorkFrame>);
    const nav = within(screen.getByRole('navigation', { name: 'Visão' }));
    expect(nav.getByRole('link', { name: 'Árvore' }).getAttribute('href')).toBe('/projetos');
    expect(nav.getByRole('link', { name: 'Lista' }).getAttribute('href')).toBe('/specs');
    expect(nav.getByRole('link', { name: 'Quadro' }).getAttribute('href')).toBe('/tarefas');
    expect(nav.getByRole('link', { name: 'Lista' }).getAttribute('aria-current')).toBe('page');
    expect(nav.getByRole('link', { name: 'Árvore' }).getAttribute('aria-current')).toBeNull();
  });

  it('os estados são chips pressionáveis', () => {
    const onStateChange = vi.fn();
    const { rerender } = render(<WorkFrame view="arvore" state="ativas" onStateChange={onStateChange}>x</WorkFrame>);
    const group = within(screen.getByRole('group', { name: 'Estado' }));
    expect(group.getAllByRole('button').map((item) => item.textContent)).toEqual(['Ativas', 'Arquivadas', 'Todas']);
    expect(group.getByRole('button', { name: 'Ativas' }).getAttribute('aria-pressed')).toBe('true');
    fireEvent.click(group.getByRole('button', { name: 'Arquivadas' }));
    expect(onStateChange).toHaveBeenCalledWith('arquivadas');
    rerender(<WorkFrame view="lista" state="ativas" states={['ativas', 'arquivadas', 'canceladas', 'todas']} counts={{ ativas: 4 }} onStateChange={onStateChange}>x</WorkFrame>);
    expect(within(screen.getByRole('group', { name: 'Estado' })).getAllByRole('button').map((item) => item.textContent)).toEqual(['Ativas (4)', 'Arquivadas', 'Canceladas', 'Todas']);
  });

  it('o botão principal copia a frase do chat', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, { clipboard: { writeText } });
    render(<WorkFrame view="arvore" state="ativas" onStateChange={vi.fn()}>x</WorkFrame>);
    fireEvent.click(screen.getByRole('button', { name: /Nova tarefa/ }));
    expect(writeText).toHaveBeenCalledWith('crie uma tarefa para …');
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('Frase copiada: cole no chat do agente.'));
  });
});
