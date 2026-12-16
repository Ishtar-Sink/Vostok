import { renderHook } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useBarHeight } from './use-bar-height';

afterEach(() => vi.unstubAllGlobals());

describe('useBarHeight', () => {
  it('grava a altura da barra em --page-bar-height e tira ao desmontar', () => {
    let notify: () => void = () => {};
    vi.stubGlobal('ResizeObserver', class { constructor(callback: () => void) { notify = callback; } observe() {} disconnect() {} });
    const bar = document.createElement('div');
    let height = 64;
    Object.defineProperty(bar, 'offsetHeight', { get: () => height });
    const { unmount } = renderHook(() => useBarHeight({ current: bar }));
    const read = () => document.documentElement.style.getPropertyValue('--page-bar-height');
    expect(read()).toBe('64px');
    height = 80;
    notify();
    expect(read()).toBe('80px');
    unmount();
    expect(read()).toBe('');
  });
});
