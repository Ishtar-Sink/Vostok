import { describe, expect, it } from 'vitest';
import { logFactsOf } from './log-facts';

describe('cabeçalho do log', () => {
  it('lê data, commit e código de saída do cabeçalho do log', () => {
    const log = '$ cmd\n# data: 2026-11-11T12:00:00Z\n# commit: 5a43c5a\n# código de saída: 0\ntest a ... ok\n';
    expect(logFactsOf(log)).toEqual({ date: '2026-11-11T12:00:00Z', commit: '5a43c5a', exitCode: '0' });
  });

  it('devolve vazio sem cabeçalho', () => {
    const empty = { date: null, commit: null, exitCode: null };
    expect(logFactsOf('test a ... ok')).toEqual(empty);
    expect(logFactsOf(null)).toEqual(empty);
  });
});
