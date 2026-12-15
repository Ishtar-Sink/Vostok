import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import popoverCss from '../../ui/popover/popover.module.css?raw';
import pageCss from './conference-page.module.css?raw';
import { HandoffToast } from './handoff-toast';

const onClose = vi.fn();
const TEXT = 'TASK-01: 2 aceitas. Próxima: TASK-02 · Início';

beforeEach(() => vi.useFakeTimers());

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  onClose.mockClear();
});

function show() {
  render(
    <section>
      <div tabIndex={-1} data-testid="visor" />
      <HandoffToast text={TEXT} onClose={onClose} />
    </section>,
  );
  return screen.getByText(TEXT).parentElement as HTMLElement;
}

const wait = (ms: number) => act(() => vi.advanceTimersByTime(ms));

/** `z-index` declarado na classe; `NaN` quando a classe não declara um número. */
function layerOf(css: string, name: string): number {
  const rule = new RegExp(`\\.${name}\\s*\\{([^}]*)\\}`).exec(css)?.[1] ?? '';
  return Number(/z-index:\s*(\d+)/.exec(rule)?.[1] ?? NaN);
}

it('some sozinho depois de 6 segundos', () => {
  show();
  wait(5999);
  expect(onClose).not.toHaveBeenCalled();
  wait(1);
  expect(onClose).toHaveBeenCalledTimes(1);
});

it('com o ponteiro em cima não some', () => {
  const toast = show();
  fireEvent.mouseEnter(toast);
  wait(20000);
  expect(onClose).not.toHaveBeenCalled();
  fireEvent.mouseLeave(toast);
  wait(6000);
  expect(onClose).toHaveBeenCalledTimes(1);
});

it('o X fecha e devolve o foco à conferência', () => {
  show();
  fireEvent.click(screen.getByRole('button', { name: 'Fechar aviso' }));
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(document.activeElement).toBe(screen.getByTestId('visor'));
});

it('a caixa de Aceitar ou Recusar fica acima do aviso da troca de tarefa', () => {
  expect(layerOf(pageCss, 'handoff')).toBeLessThan(layerOf(popoverCss, 'root'));
});
