import type { CheckItem } from '../../../ui/check-list/check-list';
import { failureReason, findLines, snippetsOf, unsearchable } from '../snippet-match';

export { snippetsOf, unsearchable };

export const NOT_SEARCHED = 'não dá para buscar';

export interface SnippetCheck extends CheckItem {
  /** Índices das linhas do log em que o texto aparece, a partir de 0. */
  lines: number[];
}

/** Resultado de cada texto: bom quando aparece no Trecho (`expectFound`) ou quando falta na Falha. */
export function checksOf(log: string, snippets: string[], expectFound: boolean): SnippetCheck[] {
  return snippets.map((snippet, index) => {
    const id = String(index);
    const reason = unsearchable(snippet);
    if (reason) return { id, label: snippet, result: `${NOT_SEARCHED}: ${reason}`, tone: 'bad', lines: [] };
    const lines = findLines(log, snippet);
    const found = lines.length > 0;
    return {
      id,
      label: snippet,
      result: found ? `apareceu · ${lines.length} ${lines.length === 1 ? 'linha' : 'linhas'}` : 'não apareceu',
      tone: found === expectFound ? 'good' : 'bad',
      lines,
    };
  });
}

/** Resultado da Falha: o texto que repete o Trecho ou tem condição não é buscado e fica em tom neutro. */
export function failureChecksOf(log: string, failure: string | undefined, excerpt: string | undefined): SnippetCheck[] {
  const snippets = snippetsOf(failure);
  return checksOf(log, snippets, false).map((check, index) => {
    const reason = failureReason(excerpt, failure ?? '', snippets[index]);
    if (!reason) return check;
    return { id: check.id, label: check.label, result: `${NOT_SEARCHED}: ${reason}`, tone: 'neutral', lines: [] };
  });
}

export const isVisual = (label: string) => label === 'Print' || label === 'Vídeo';

const EXIT_CODE = /^# código de saída: (\d+)/;

/** Código de saída gravado na quarta linha do log; null quando o texto não o traz. */
export function exitCodeOf(text: string | null): string | null {
  if (!text) return null;
  return EXIT_CODE.exec(text.split('\n', 4)[3] ?? '')?.[1] ?? null;
}

export interface Verification {
  exitCode: string | null;
  excerptFound: number;
  excerptSearched: number;
  failureFound: number;
  failureSearched: number;
  notSearched: number;
  diverges: boolean;
}

const wasSearched = (check: SnippetCheck) => !check.result.startsWith(NOT_SEARCHED);

/** Resumo da verificação automática: o que apareceu no log e se há divergência. */
export function verificationOf(checks: Record<'excerpt' | 'failure', SnippetCheck[]>, exitCode: string | null): Verification {
  const excerpt = checks.excerpt.filter(wasSearched);
  const failure = checks.failure.filter(wasSearched);
  const excerptFound = excerpt.filter((check) => check.lines.length > 0).length;
  const failureFound = failure.filter((check) => check.lines.length > 0).length;
  const notSearched = checks.excerpt.length - excerpt.length + checks.failure.length - failure.length;
  const diverges = (exitCode !== null && exitCode !== '0') || excerptFound < excerpt.length || failureFound > 0;
  return { exitCode, excerptFound, excerptSearched: excerpt.length, failureFound, failureSearched: failure.length, notSearched, diverges };
}
