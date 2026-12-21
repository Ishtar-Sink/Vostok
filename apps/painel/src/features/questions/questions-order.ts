import { allQuestions, matchesFilter, type QuestionFilter } from './questions-rules';
import type { Question, QuestionsDocument } from './questions-types';

export interface QuestionGroup {
  key: string;
  label: string;
  items: Question[];
}

function groupLabel(document: QuestionsDocument, question: Question, inherited: boolean): string {
  if (inherited) return `Herdadas de ${question.escopo}`;
  return question.specs && question.specs.length > 0 ? question.specs.join(', ') : document.escopo;
}

export function groupsOf(document: QuestionsDocument, filter?: QuestionFilter): QuestionGroup[] {
  const groups: QuestionGroup[] = [];
  const place = (question: Question, inherited: boolean) => {
    if (filter && !matchesFilter(filter, question)) return;
    const label = groupLabel(document, question, inherited);
    const found = groups.find((group) => group.key === label);
    if (found) found.items.push(question);
    else groups.push({ key: label, label, items: [question] });
  };
  document.perguntas.forEach((question) => place(question, false));
  document.herdadas.forEach((question) => place(question, true));
  return groups;
}

export const orderOf = (document: QuestionsDocument): Question[] => groupsOf(document).flatMap((group) => group.items);

export function neighbor(order: Question[], id: string, delta: number): Question | null {
  const index = order.findIndex((question) => question.id === id);
  if (index < 0) return null;
  return order[index + delta] ?? null;
}

export function firstOpen(order: Question[]): Question | null {
  return order.find((question) => question.estado === 'pendente') ?? order.find((question) => question.estado === 'rever') ?? order[0] ?? null;
}

export function specsOf(document: QuestionsDocument): string[] {
  if (!document.escopo.startsWith('PRJ-')) return [document.escopo];
  const specs: string[] = [];
  for (const question of allQuestions(document)) {
    for (const spec of question.specs ?? []) if (!specs.includes(spec)) specs.push(spec);
  }
  return specs;
}

export function questionHref(scope: string, view?: string): string {
  const base = `/refinar/${scope}`;
  return view ? `${base}?pergunta=${encodeURIComponent(view)}` : base;
}
