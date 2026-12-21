import { useEffect, useRef } from 'react';

export type QuestionKeyAction =
  | { type: 'option'; index: number }
  | { type: 'other' }
  | { type: 'recommended' }
  | { type: 'next' }
  | { type: 'previous' };

const NON_TEXT_INPUTS = ['radio', 'checkbox', 'button', 'submit', 'reset', 'range', 'file'];
const OPEN_DIALOG = '[role="dialog"], dialog[open]';
const FIRST_OPTION_KEY = 1;
const LAST_OPTION_KEY = 5;

export function isTextTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true;
  if (target.isContentEditable || target.hasAttribute('contenteditable')) return true;
  return target instanceof HTMLInputElement && !NON_TEXT_INPUTS.includes(target.type);
}

function plainKeyAction(key: string): QuestionKeyAction | null {
  const digit = Number(key);
  if (/^\d$/.test(key) && digit >= FIRST_OPTION_KEY && digit <= LAST_OPTION_KEY) return { type: 'option', index: digit - FIRST_OPTION_KEY };
  if (key === '0') return { type: 'other' };
  if (key === 'r' || key === 'R') return { type: 'recommended' };
  return null;
}

export function actionOf(event: KeyboardEvent): QuestionKeyAction | null {
  if (event.defaultPrevented || event.repeat || isTextTarget(event.target) || document.querySelector(OPEN_DIALOG)) return null;
  const { ctrlKey, metaKey, altKey, shiftKey } = event;
  if (!ctrlKey && !metaKey && !altKey && !shiftKey) return plainKeyAction(event.key);
  if (event.key === 'Enter' && (ctrlKey || metaKey) && !altKey && !shiftKey) return { type: 'next' };
  if (event.key === 'ArrowLeft' && altKey && !ctrlKey && !metaKey && !shiftKey) return { type: 'previous' };
  return null;
}

/** Liga os atalhos da pergunta na janela; `onAction` fica num ref para não religar a cada render. */
export function useQuestionKeys(onAction: (action: QuestionKeyAction) => void, enabled: boolean) {
  const handler = useRef(onAction);
  handler.current = onAction;
  useEffect(() => {
    if (!enabled) return undefined;
    const listen = (event: KeyboardEvent) => {
      const action = actionOf(event);
      if (!action) return;
      event.preventDefault();
      handler.current(action);
    };
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, [enabled]);
}
