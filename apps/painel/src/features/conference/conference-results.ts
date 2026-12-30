import type { OpenSpec } from '../../shared/api';
import type { BadgeTone } from '../../ui/badge/badge';
import { itemKey, plural, resultCounts, resultParts, sameTask, type Decision, type QueueItem, type ResultCounts, type Session } from './conference-queue';

export interface TaskResult {
  spec: string;
  task: string;
  title: string;
  /** Contagem da tarefa, como "6 aceitas · 1 recusada". */
  summary: string;
  outcome: { label: string; tone: BadgeTone };
}

interface OutsideCounts {
  rejected: number;
  blocked: number;
  missing: number;
}

const SEPARATOR = ' · ';
const READY: TaskResult['outcome'] = { label: 'pronta para finalizar', tone: 'success' };
const REJECTED: TaskResult['outcome'] = { label: 'volta para correção', tone: 'danger' };
const INCOMPLETE: TaskResult['outcome'] = { label: 'conferência incompleta', tone: 'warning' };
const SKIPPED: TaskResult['outcome'] = { label: 'pulada', tone: 'warning' };
const LEFT: TaskResult['outcome'] = { label: 'saiu da lista', tone: 'success' };

/** O que a tarefa tem fora da fila: a recusada ou a bloqueada numa visita anterior e a não gerada. */
function outsideCounts(specs: OpenSpec[], spec: string, task: string): OutsideCounts {
  const counts = specs.find((item) => item.meta.id === spec)?.tasks.find((item) => item.id === task)?.evidence_counts;
  return { rejected: counts?.recusadas ?? 0, blocked: counts?.bloqueadas ?? 0, missing: counts?.nao_geradas ?? 0 };
}

function outcomeOf(counts: ResultCounts, outside: OutsideCounts): TaskResult['outcome'] {
  if (counts.rejected + outside.rejected > 0) return REJECTED;
  return counts.skipped + counts.blocked + outside.blocked + outside.missing > 0 ? INCOMPLETE : READY;
}

type OutcomeRule = (counts: ResultCounts, task: Session['tasks'][number]) => TaskResult['outcome'];

function resultsOf(session: Session, decisions: ReadonlyMap<string, Decision>, skipped: ReadonlySet<string>, outcome: OutcomeRule): TaskResult[] {
  return session.tasks.map((task) => {
    const ofTask = session.items.filter((item) => sameTask(item, task));
    const counts = resultCounts(ofTask, decisions, skipped);
    return {
      spec: task.spec,
      task: task.task,
      title: task.task_title,
      summary: resultParts(counts).join(SEPARATOR),
      outcome: outcome(counts, task),
    };
  });
}

export function taskResults(session: Session, decisions: ReadonlyMap<string, Decision>, skipped: ReadonlySet<string>, specs: OpenSpec[]): TaskResult[] {
  return resultsOf(session, decisions, skipped, (counts, task) => outcomeOf(counts, outsideCounts(specs, task.spec, task.task)));
}

function laterOutcome(counts: ResultCounts): TaskResult['outcome'] {
  if (counts.rejected > 0) return REJECTED;
  return counts.skipped > 0 ? SKIPPED : LEFT;
}

export function laterResults(session: Session, decisions: ReadonlyMap<string, Decision>, skipped: ReadonlySet<string>): TaskResult[] {
  return resultsOf(session, decisions, skipped, laterOutcome);
}

/** O total da visita, como "38 aceitas · 1 recusada · 3 tarefas". */
export function totalText(session: Session, counts: ResultCounts): string {
  return [...resultParts(counts), plural(session.tasks.length, 'tarefa', 'tarefas')].join(SEPARATOR);
}

/** Uma frase para o chat por spec, sem repetir. */
export function phrasesOf(specs: string[]): string[] {
  return [...new Set(specs)].map((spec) => `conferi a ${spec}`);
}

export function chatPhrases(session: Session): string[] {
  return phrasesOf(session.tasks.map((task) => task.spec));
}

export function rejectedSpecs(items: QueueItem[], decisions: ReadonlyMap<string, Decision>): string[] {
  return [...new Set(items.filter((item) => decisions.get(itemKey(item)) === 'recusada').map((item) => item.spec))];
}

export function exitLabel(pending: number): string {
  return pending === 0 ? 'Início' : `Início (${plural(pending, 'pendência', 'pendências')})`;
}
