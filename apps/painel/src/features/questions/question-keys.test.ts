import { afterEach, describe, expect, it } from 'vitest';
import { actionOf, isTextTarget } from './question-keys';

afterEach(() => {
  document.body.innerHTML = '';
});

function mount(html: string): HTMLElement {
  const holder = document.createElement('div');
  holder.innerHTML = html;
  document.body.appendChild(holder);
  return holder.firstElementChild as HTMLElement;
}

function press(init: KeyboardEventInit, target?: HTMLElement) {
  const element = target ?? mount('<span></span>');
  const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });
  element.dispatchEvent(event);
  return event;
}

describe('isTextTarget', () => {
  it('isTextTarget reconhece textarea, input de texto, select e contenteditable', () => {
    expect(isTextTarget(mount('<textarea></textarea>'))).toBe(true);
    expect(isTextTarget(mount('<input type="text">'))).toBe(true);
    expect(isTextTarget(mount('<input>'))).toBe(true);
    expect(isTextTarget(mount('<select></select>'))).toBe(true);
    expect(isTextTarget(mount('<div contenteditable="true"></div>'))).toBe(true);
  });

  it('isTextTarget não trata radio, checkbox e botão como campo', () => {
    expect(isTextTarget(mount('<input type="radio">'))).toBe(false);
    expect(isTextTarget(mount('<input type="checkbox">'))).toBe(false);
    expect(isTextTarget(mount('<button></button>'))).toBe(false);
    expect(isTextTarget(null)).toBe(false);
  });
});

describe('actionOf', () => {
  it('actionOf mapeia os atalhos de opção, Outro, recomendação, próxima e volta', () => {
    expect(actionOf(press({ key: '1' }))).toEqual({ type: 'option', index: 0 });
    expect(actionOf(press({ key: '5' }))).toEqual({ type: 'option', index: 4 });
    expect(actionOf(press({ key: '0' }))).toEqual({ type: 'other' });
    expect(actionOf(press({ key: 'r' }))).toEqual({ type: 'recommended' });
    expect(actionOf(press({ key: 'R' }))).toEqual({ type: 'recommended' });
    expect(actionOf(press({ key: 'Enter', ctrlKey: true }))).toEqual({ type: 'next' });
    expect(actionOf(press({ key: 'Enter', metaKey: true }))).toEqual({ type: 'next' });
    expect(actionOf(press({ key: 'ArrowLeft', altKey: true }))).toEqual({ type: 'previous' });
  });

  it('actionOf ignora as teclas com o alvo num campo de texto', () => {
    const field = mount('<textarea></textarea>');
    for (const init of [{ key: '2' }, { key: '0' }, { key: 'r' }, { key: 'Enter', ctrlKey: true }, { key: 'ArrowLeft', altKey: true }]) {
      expect(actionOf(press(init, field))).toBeNull();
    }
  });

  it('actionOf ignora 1 com Ctrl, Alt, Meta ou Shift e R com Ctrl', () => {
    for (const mod of ['ctrlKey', 'altKey', 'metaKey', 'shiftKey']) {
      expect(actionOf(press({ key: '1', [mod]: true }))).toBeNull();
    }
    expect(actionOf(press({ key: 'r', ctrlKey: true }))).toBeNull();
  });

  it('actionOf ignora tecla repetida e evento já tratado', () => {
    expect(actionOf(press({ key: '1', repeat: true }))).toBeNull();
    const target = mount('<span></span>');
    target.addEventListener('keydown', (event) => event.preventDefault());
    expect(actionOf(press({ key: '1' }, target))).toBeNull();
  });

  it('actionOf ignora Alt+→, Enter sem Ctrl e Ctrl+← sem Alt', () => {
    expect(actionOf(press({ key: 'ArrowRight', altKey: true }))).toBeNull();
    expect(actionOf(press({ key: 'Enter' }))).toBeNull();
    expect(actionOf(press({ key: 'ArrowLeft', ctrlKey: true }))).toBeNull();
  });

  it('actionOf ignora a tecla com um diálogo aberto', () => {
    mount('<div role="dialog"></div>');
    expect(actionOf(press({ key: '1' }))).toBeNull();
  });
});
