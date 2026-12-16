import { vi } from 'vitest';
import { COMPACT_QUERY } from '../../ui/app-shell/app-shell.constants';

export function stubMatchMedia(compact: boolean) {
  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: compact && query === COMPACT_QUERY,
    media: query,
    onchange: null,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    addListener: vi.fn(),
    removeListener: vi.fn(),
    dispatchEvent: vi.fn(),
  }));
}
