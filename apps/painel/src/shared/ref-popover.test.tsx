import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { useReferencePopover } from './ref-popover';
import type { ReferenceIndex } from './references';

const index: ReferenceIndex = new Map([
  ['RF-01', { id: 'RF-01', section: 'Requisitos funcionais', fields: [['Requisito', 'Usar React 19']], text: 'O painel roda em React' }],
]);

function Harness() {
  const { bind, popover } = useReferencePopover(index);
  return (
    <>
      <div ref={bind}>
        <button type="button" className="ref" data-ref="RF-01">
          RF-01
        </button>
      </div>
      {popover}
    </>
  );
}

afterEach(cleanup);

function openReference() {
  render(<Harness />);
  const button = screen.getByRole('button', { name: 'RF-01' });
  button.focus();
  fireEvent.click(button);
  return button;
}

describe('useReferencePopover', () => {
  it('um clique abre a referência com o nome RF-01', () => {
    const button = openReference();
    const dialog = screen.getByRole('dialog', { name: 'Referência RF-01' });
    expect(dialog.textContent).toContain('O painel roda em React');
    expect(button.getAttribute('aria-expanded')).toBe('true');
  });

  it('Esc fecha e devolve o foco ao botão', () => {
    const button = openReference();
    fireEvent.keyDown(document.body, { key: 'Escape' });
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(button.getAttribute('aria-expanded')).toBe('false');
    expect(document.activeElement).toBe(button);
  });

  it('clique fora fecha', () => {
    openReference();
    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('não tem violações de axe', async () => {
    openReference();
    const { violations } = await axe.run(document.body);
    expect(violations).toEqual([]);
  });

  it('a caixa fica no body e tem aria-modal falso', () => {
    openReference();
    const dialog = screen.getByRole('dialog');
    expect(dialog.getAttribute('aria-modal')).toBe('false');
    expect(dialog.parentElement).toBe(document.body);
  });
});
