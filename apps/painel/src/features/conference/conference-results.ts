import type { OpenSpec } from '../../shared/api';
import type { BadgeTone } from '../../ui/badge/badge';
import { plural, resultCounts, resultParts, sameTask, type Decision, type ResultCounts, type Session } from './conference-queue';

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
  missing: number;
}

const SEPARATOR = ' · ';
const READY: TaskResult['outcome'] = { label: 'pronta para finalizar', tone: 'success' };
const REJECTED: TaskResult['outcome'] = { label: 'volta para correção', tone: 'danger' };
const INCOMPLETE: TaskResult['outcome'] = { label: 'conferência incompleta', tone: 'warning' };

/** O que a tarefa tem fora da fila: a recusada numa visita anterior e a não gerada. */
function outsideCounts(specs: OpenSpec[], spec: string, task: string): OutsideCounts {
  const counts = specs.find((item) => item.meta.id === spec)?.tasks.find((item) => item.id === task)?.evidence_counts;
  return { rejected: counts?.recusadas ?? 0, missing: counts?.nao_geradas ?? 0 };
}

function outcomeOf(counts: ResultCounts, outside: OutsideCounts): TaskResult['outcome'] {
  if (counts.rejected + outside.rejected > 0) return REJECTED;
  return counts.skipped + outside.missing > 0 ? INCOMPLETE : READY;
}

export function taskResults(session: Session, decisions: ReadonlyMap<string, Decision>, skipped: ReadonlySet<string>, specs: OpenSpec[]): TaskResult[] {
  return session.tasks.map((task) => {
    const ofTask = session.items.filter((item) => sameTask(item, task));
    const counts = resultCounts(ofTask, decisions, skipped);
    return {
      spec: task.spec,
      task: task.task,
      title: task.task_title,
      summary: resultParts(counts).join(SEPARATOR),
      outcome: outcomeOf(counts, outsideCounts(specs, task.spec, task.task)),
    };
  });
}

/** O total da visita, como "38 aceitas · 1 recusada · 3 tarefas". */
export function totalText(session: Session, counts: ResultCounts): string {
  return [...resultParts(counts), plural(session.tasks.length, 'tarefa', 'tarefas')].join(SEPARATOR);
}

/** Uma frase para o chat por spec da fila. */
export function chatPhrases(session: Session): string[] {
  return [...new Set(session.tasks.map((task) => task.spec))].map((spec) => `conferi a ${spec}`);
}

export function exitLabel(pending: number): string {
  return pending === 0 ? 'Início' : `Início (${plural(pending, 'pendência', 'pendências')})`;
}
