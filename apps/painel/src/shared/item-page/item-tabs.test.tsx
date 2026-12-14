import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { ItemTabs, useItemTabs, type ItemTabsState } from './item-tabs';

let state: ItemTabsState;

function Page({ withTasks = true }: { withTasks?: boolean }) {
  state = useItemTabs('spec', { requisitos: 'documento' });
  return (
    <>
      <ItemTabs
        state={state}
        level="spec"
        facts={{ hasTasks: withTasks }}
        label="Abas do item"
        tabs={[
          withTasks ? { id: 'tarefas', label: 'Tarefas', count: 3, panel: 'corpo das tarefas' } : null,
          null,
          { id: 'documento', label: 'Documento', panel: 'corpo do documento' },
          { id: 'dados', label: 'Dados', panel: 'corpo dos dados' },
        ]}
      />
      <button type="button" onClick={() => state.select('dados')}>revelar</button>
    </>
  );
}

const selected = () => {
  const active = screen.getAllByRole('tab').filter((tab) => tab.getAttribute('aria-selected') === 'true');
  expect(active.length).toBe(1);
  return active[0].textContent;
};

afterEach(() => { cleanup(); window.location.hash = ''; history.replaceState(null, '', '/'); });

describe('ItemTabs', () => {
  it('sem âncora abre a primeira aba', () => {
    render(<Page />);
    expect(selected()).toBe('Tarefas3');
    expect(screen.getByText('corpo das tarefas')).toBeTruthy();
  });

  it('a âncora abre a aba dela', () => {
    window.location.hash = '#dados';
    render(<Page />);
    expect(selected()).toBe('Dados');
  });

  it('a âncora mapeada abre a aba que a contém', () => {
    window.location.hash = '#requisitos';
    render(<Page />);
    expect(selected()).toBe('Documento');
  });

  it('âncora desconhecida abre a primeira aba', () => {
    window.location.hash = '#outra';
    render(<Page />);
    expect(selected()).toBe('Tarefas3');
  });

  it('clicar numa aba troca o painel e só um fica à vista', () => {
    render(<Page />);
    fireEvent.click(screen.getByRole('tab', { name: 'Documento' }));
    expect(selected()).toBe('Documento');
    expect(screen.getByText('corpo do documento')).toBeTruthy();
    expect(screen.queryByText('corpo das tarefas')).toBeNull();
  });

  it('select abre a aba pedida', () => {
    render(<Page />);
    fireEvent.click(screen.getByRole('button', { name: 'revelar' }));
    expect(selected()).toBe('Dados');
    expect(screen.getByText('corpo dos dados')).toBeTruthy();
  });

  it('a aba nula não aparece', () => {
    render(<Page />);
    expect(screen.getAllByRole('tab').length).toBe(3);
  });

  it('o parâmetro aba abre a aba dela', () => {
    history.replaceState(null, '', '/specs/SPEC-1?aba=dados');
    render(<Page />);
    expect(selected()).toBe('Dados');
  });

  it('o parâmetro aba vale mais que a âncora', () => {
    history.replaceState(null, '', '/specs/SPEC-1?aba=dados#documento');
    render(<Page />);
    expect(selected()).toBe('Dados');
  });

  it('aba desconhecida no endereço abre a aba padrão', () => {
    history.replaceState(null, '', '/specs/SPEC-1?aba=nada');
    const first = render(<Page />);
    expect(selected()).toBe('Tarefas3');
    first.unmount();
    history.replaceState(null, '', '/specs/SPEC-1?aba=plano');
    render(<Page />);
    expect(selected()).toBe('Tarefas3');
  });

  it('escolher uma aba grava o parâmetro aba no endereço', () => {
    history.replaceState(null, '', '/specs/SPEC-1#requisitos');
    render(<Page />);
    fireEvent.click(screen.getByRole('tab', { name: 'Documento' }));
    expect(window.location.pathname).toBe('/specs/SPEC-1');
    expect(window.location.search).toBe('?aba=documento');
    expect(window.location.hash).toBe('');
  });

  it('a aba padrão não entra no endereço', () => {
    render(<Page />);
    fireEvent.click(screen.getByRole('tab', { name: 'Dados' }));
    fireEvent.click(screen.getByRole('tab', { name: /Tarefas/ }));
    expect(window.location.search).toBe('');
  });

  it('o Voltar do navegador relê o endereço', () => {
    render(<Page />);
    fireEvent.click(screen.getByRole('tab', { name: 'Documento' }));
    history.replaceState(null, '', '/specs/SPEC-1?aba=dados');
    act(() => { window.dispatchEvent(new PopStateEvent('popstate')); });
    expect(selected()).toBe('Dados');
    history.replaceState(null, '', '/specs/SPEC-1');
    act(() => { window.dispatchEvent(new PopStateEvent('popstate')); });
    expect(selected()).toBe('Tarefas3');
  });

  it('a contagem aparece na pílula', () => {
    render(<Page />);
    expect(screen.getByRole('tab', { name: /Tarefas/ }).textContent).toBe('Tarefas3');
    expect(screen.getByRole('tab', { name: 'Documento' }).textContent).toBe('Documento');
  });

  it('a aba padrão do nível segue defaultTab', () => {
    render(<Page withTasks={false} />);
    expect(selected()).toBe('Documento');
  });

  it('as abas são pílulas', () => {
    render(<Page />);
    for (const tab of screen.getAllByRole('tab')) expect(tab.className).toMatch(/pill/);
  });

  it('não usa seção recolhida', () => {
    const { container } = render(<Page />);
    expect(container.querySelector('details')).toBeNull();
  });

  it('sem violação de axe', async () => {
    const { container } = render(<Page />);
    const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(result.violations).toEqual([]);
  });
});
