import { describe, expect, it } from 'vitest';
import { lineageItems } from './lineage';

describe('lineageItems de /refinar', () => {
  it('a trilha de /refinar mostra Início e Refinar SPEC-001', () => {
    const items = lineageItems({ page: 'questions', scope: 'SPEC-001', view: null }, []);
    expect(items).toHaveLength(2);
    expect(items[0].label).toBe('Início');
    expect(items[1].label).toBe('Refinar SPEC-001');
    expect(items[1].href).toBeUndefined();
  });
});
