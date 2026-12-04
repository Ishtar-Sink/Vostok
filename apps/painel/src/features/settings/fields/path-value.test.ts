import { describe, expect, it } from 'vitest';
import { toKeyPath } from './path-value';

describe('toKeyPath', () => {
  it('tira o prefixo da pasta do harness', () => {
    expect(toKeyPath('vostok/work/specs', 'harness', 'vostok')).toBe('work/specs');
  });

  it('a própria pasta do harness vira ponto', () => {
    expect(toKeyPath('vostok', 'harness', 'vostok')).toBe('.');
  });

  it('pasta fora do harness sobe com ..', () => {
    expect(toKeyPath('docs', 'harness', 'vostok')).toBe('../docs');
    expect(toKeyPath('', 'harness', 'vostok')).toBe('..');
    expect(toKeyPath('docs', 'harness', 'tools/vostok')).toBe('../../docs');
  });

  it('base projeto mantém o caminho da raiz', () => {
    expect(toKeyPath('assets/logo.svg', 'projeto', 'vostok')).toBe('assets/logo.svg');
    expect(toKeyPath('', 'projeto', 'vostok')).toBe('.');
  });
});
