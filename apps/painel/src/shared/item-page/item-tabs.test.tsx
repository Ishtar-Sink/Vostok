import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { ItemTabs, useItemTabs, type ItemTabsState } from './item-tabs';

let state: ItemTabsState;

function Page() {
  state = useItemTabs({ requisitos: 'documento' });
  return (
    <>
      <ItemTabs
        state={state}
        label="Abas do item"
        tabs={[
          { id: 'filhos', label: 'Filhos', panel: 'corpo dos filhos' },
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

afterEach(() => { cleanup(); window.location.hash = ''; });

describe('ItemTabs', () => {
  it('sem âncora abre a primeira aba', () => {
    render(<Page />);
    expect(selected()).toBe('Filhos');
    expect(screen.getByText('corpo dos filhos')).toBeTruthy();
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
    expect(selected()).toBe('Filhos');
  });

  it('clicar numa aba troca o painel e só um fica à vista', () => {
    render(<Page />);
    fireEvent.click(screen.getByRole('tab', { name: 'Documento' }));
    expect(selected()).toBe('Documento');
    expect(screen.getByText('corpo do documento')).toBeTruthy();
    expect(screen.queryByText('corpo dos filhos')).toBeNull();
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
