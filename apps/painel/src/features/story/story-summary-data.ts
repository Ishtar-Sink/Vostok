import type { SpecDetail, TaskSummary } from '../../shared/api';
import type { Reference, ReferenceIndex } from '../../shared/references';
import { STORY_SITUATIONS } from '../../shared/status';
import type { StoryDetail, StorySituation } from '../../shared/story-api';
import type { BadgeTone } from '../../ui/badge/badge';

export interface StoryRequirement {
  id: string;
  text: string;
  /** Todas as tarefas da spec que cobrem o requisito, inclusive de outras histórias. */
  tasks: string[];
  state: { label: string; tone: BadgeTone };
}

const DELIVERED = { label: 'entregue', tone: 'success' } as const;
const OPEN = { label: 'em aberto', tone: 'neutral' } as const;
const DROPPED = { label: 'não entregue', tone: 'warning' } as const;

const covers = (task: TaskSummary): string[] => task.covers.match(/[A-Z]{1,4}-\d+/g) ?? [];

function requirementState(tasks: TaskSummary[]): StoryRequirement['state'] {
  const kept = tasks.filter(({ status }) => status !== 'cancelled');
  if (kept.length === 0) return DROPPED;
  return kept.every(({ status }) => status === 'done') ? DELIVERED : OPEN;
}

/** O texto da linha da spec: o requisito ou, no caso de borda, a situação e o que se espera. */
function requirementText(reference?: Reference): string {
  if (!reference) return 'Sem texto na spec.';
  if (reference.text) return reference.text;
  const size = reference.id.startsWith('CB-') ? 2 : 1;
  return reference.fields.slice(0, size).map(([, value]) => value).filter(Boolean).join(': ');
}

/** Os requisitos que as tarefas da história cobrem, na ordem da spec; os casos de teste ficam nos critérios. */
export function storyRequirements(detail: SpecDetail, story: StoryDetail, references: ReferenceIndex): StoryRequirement[] {
  const covered = new Set(story.tasks.flatMap((task) => task.covers).filter((id) => !id.startsWith('CT-')));
  const known = [...references.keys()].filter((id) => covered.has(id));
  const unknown = [...covered].filter((id) => !references.has(id));
  return [...known, ...unknown].map((id) => {
    const tasks = detail.tasks.filter((task) => covers(task).includes(id));
    return { id, text: requirementText(references.get(id)), tasks: tasks.map((task) => task.id), state: requirementState(tasks) };
  });
}

/** Quantas provas há em cada situação. */
export function proofsText({ evidences }: StoryDetail): string {
  const situations = Object.keys(STORY_SITUATIONS) as StorySituation[];
  const counts = situations.map((situation) => [evidences.filter((proof) => proof.situation === situation).length, STORY_SITUATIONS[situation].label] as const);
  const found = counts.filter(([count]) => count > 0).map(([count, label]) => `${String(count)} ${label}`);
  return found.length > 0 ? found.join(', ') : 'nenhuma';
}

/** As histórias que esperam por esta. */
export function releasedBy({ stories = [] }: SpecDetail, story: StoryDetail): string[] {
  return stories.filter((other) => other.depends_on.includes(story.id)).map(({ id }) => id);
}
