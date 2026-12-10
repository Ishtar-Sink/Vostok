import { describe, expect, it } from 'vitest';
import { waitingAge } from './waiting-age';

const NOW = Date.parse('2026-12-10T12:00:00Z');
const ago = (ms: number) => new Date(NOW - ms).toISOString();
const MIN = 60_000;
const HOUR = 60 * MIN;

describe('waitingAge', () => {
  it('sem data ou com data inválida não devolve nada', () => {
    expect(waitingAge('', NOW)).toBeUndefined();
    expect(waitingAge('abc', NOW)).toBeUndefined();
  });

  it('abaixo de 1 minuto é agora', () => {
    expect(waitingAge(ago(30_000), NOW)).toBe('agora');
  });

  it('abaixo de 1 hora conta minutos', () => {
    expect(waitingAge(ago(5 * MIN), NOW)).toBe('há 5 min');
  });

  it('abaixo de 1 dia conta horas', () => {
    expect(waitingAge(ago(3 * HOUR), NOW)).toBe('há 3 h');
  });

  it('abaixo de 2 dias é ontem', () => {
    expect(waitingAge(ago(30 * HOUR), NOW)).toBe('ontem');
  });

  it('depois conta dias', () => {
    expect(waitingAge(ago(72 * HOUR), NOW)).toBe('há 3 dias');
  });
});
