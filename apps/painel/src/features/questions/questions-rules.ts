import type { Question, QuestionReply, QuestionsDocument } from './questions-types';

export type QuestionKind = 'recomendada' | 'outra' | 'outro' | 'pendente' | 'bloqueada' | 'nao_se_aplica' | 'rever';
export type QuestionFilter = 'todas' | 'pendentes' | 'respondidas' | 'comentario';

const KINDS: QuestionKind[] = ['recomendada', 'outra', 'outro', 'pendente', 'bloqueada', 'nao_se_aplica', 'rever'];
const ANSWERED_KINDS: QuestionKind[] = ['recomendada', 'outra', 'outro'];
const OPEN_KINDS: QuestionKind[] = ['pendente', 'bloqueada', 'rever'];
const OTHER_OPTION = 'outro';
const TWO_DIGITS = 2;

export function kindOf(question: Question): QuestionKind {
  if (question.estado !== 'respondida') return question.estado;
  if (question.vigente?.opcao === OTHER_OPTION) return 'outro';
  return question.vigente?.opcao === question.recomendada ? 'recomendada' : 'outra';
}

export function countByKind(list: Question[]): Record<QuestionKind, number> {
  const counts = Object.fromEntries(KINDS.map((kind) => [kind, 0])) as Record<QuestionKind, number>;
  for (const question of list) counts[kindOf(question)] += 1;
  return counts;
}

export const isUnresolved = (question: Question) => question.estado === 'pendente' || question.estado === 'rever';

export const unresolved = (list: Question[]) => list.filter(isUnresolved);

// a bloqueada espera uma pergunta que já trava a conclusão (RF-27), por isso não conta sozinha
export const canConclude = (list: Question[]) => unresolved(list).length === 0;

export function matchesFilter(filter: QuestionFilter, question: Question): boolean {
  const kind = kindOf(question);
  if (filter === 'pendentes') return OPEN_KINDS.includes(kind);
  if (filter === 'respondidas') return ANSWERED_KINDS.includes(kind);
  if (filter === 'comentario') return (question.vigente?.comentario.trim() ?? '') !== '';
  return true;
}

export const allQuestions = (document: QuestionsDocument): Question[] => [...document.perguntas, ...document.herdadas];

const twoDigits = (value: number) => String(value).padStart(TWO_DIGITS, '0');

export function savedLabel(reply: QuestionReply): string {
  const date = new Date(reply.data);
  return `Salvo às ${twoDigits(date.getHours())}:${twoDigits(date.getMinutes())} · ${reply.origem}`;
}
