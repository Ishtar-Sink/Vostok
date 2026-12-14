import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { PaneTabs } from './pane-tabs';

afterEach(cleanup);

const tabs = [
  { id: 'side', label: 'Explicação', controls: 'p-side' },
  { id: 'main', label: 'Evidência', controls: 'p-main' },
];

describe('PaneTabs', () => {
  it('mostra as duas abas com a escolhida marcada', () => {
    render(<PaneTabs label="Partes" tabs={tabs} value="main" onChange={() => {}} />);
    const items = screen.getAllByRole('tab');
    expect(items).toHaveLength(2);
    expect(screen.getByRole('tab', { name: 'Evidência' }).getAttribute('aria-selected')).toBe('true');
    expect(screen.getByRole('tab', { name: 'Explicação' }).getAttribute('aria-selected')).toBe('false');
    expect(screen.getByRole('tablist', { name: 'Partes' })).toBeTruthy();
  });

  it('liga cada aba ao painel que controla', () => {
    render(<PaneTabs label="Partes" tabs={tabs} value="side" onChange={() => {}} />);
    expect(screen.getByRole('tab', { name: 'Explicação' }).getAttribute('aria-controls')).toBe('p-side');
    expect(screen.getByRole('tab', { name: 'Evidência' }).getAttribute('aria-controls')).toBe('p-main');
  });

  it('chama onChange com o id da aba clicada', () => {
    const onChange = vi.fn();
    render(<PaneTabs label="Partes" tabs={tabs} value="main" onChange={onChange} />);
    fireEvent.click(screen.getByRole('tab', { name: 'Explicação' }));
    expect(onChange).toHaveBeenCalledWith('side');
  });

  it('marca a raiz com data-pane-tabs', () => {
    const { container } = render(<PaneTabs label="Partes" tabs={tabs} value="side" onChange={() => {}} />);
    expect(container.querySelector('[data-pane-tabs]')).toBeTruthy();
  });
});
