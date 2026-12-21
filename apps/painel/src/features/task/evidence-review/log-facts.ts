import { exitCodeOf } from './snippet-checks';

export interface LogFacts {
  date: string | null;
  commit: string | null;
  exitCode: string | null;
}

const HEADER_LINES = 4;
const DATE = /^# data: (.+)$/;
const COMMIT = /^# commit: (\S+)$/;

/** Data, commit e código de saída gravados no cabeçalho do log. */
export function logFactsOf(text: string | null): LogFacts {
  const header = text ? text.split('\n', HEADER_LINES) : [];
  const find = (pattern: RegExp) => header.map((line) => pattern.exec(line)?.[1]).find(Boolean) ?? null;
  return { date: find(DATE), commit: find(COMMIT), exitCode: exitCodeOf(text) };
}
