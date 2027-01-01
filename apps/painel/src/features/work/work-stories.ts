import type { Overview, TaskSummary } from '../../shared/api';
import { pendencyText } from '../../shared/attention';
import type { ItemNotice } from '../../shared/item-page/item-notices';
import { STORY_STATES } from '../../shared/status';
import type { StorySummary } from '../../shared/story-api';
import { storyHref } from '../../shared/work-address';
import type { WorkRow } from './work-rows';

/** As histórias que só esperam o aceite do usuário. */
export const awaitingAccept = (stories: StorySummary[]): StorySummary[] => stories.filter((story) => story.state === 'ready');

function storyNotes({ depends_on, current }: StorySummary): string[] {
  const notes = depends_on.length > 0 ? [`depende de ${depends_on.join(', ')}`] : [];
  return current ? [...notes, 'história da vez'] : notes;
}

export function storyRow(spec: string, story: StorySummary, depth: number, archived: boolean): WorkRow {
  const { label, tone } = STORY_STATES[story.state];
  const awaits = !archived && story.state === 'ready';
  return {
    key: `${spec}/${story.id}`,
    level: 'story',
    id: story.id,
    title: story.title,
    detail: storyNotes(story),
    status: story.state,
    statusLabel: label,
    tone,
    parent: spec,
    done: story.done,
    total: story.total,
    href: storyHref(spec, story.id),
    depth,
    hasChildren: true,
    archived,
    pendency: awaits ? pendencyText('approval', 1) : '',
    pendencyTone: awaits ? 'primary' : undefined,
    wave: '',
    persona: '',
  };
}

/** As histórias que aparecem: todas ou, com um filtro ligado, as das tarefas que sobraram e as que esperam o aceite. */
export function shownStories(stories: StorySummary[], tasks: TaskSummary[], narrowed: boolean, awaiting: StorySummary[] = []): StorySummary[] {
  if (!narrowed) return stories;
  const withTasks = new Set(tasks.map((task) => task.story));
  return stories.filter((story) => withTasks.has(story.id) || awaiting.includes(story));
}

/** As tarefas fora das histórias mostradas, que ficam direto na spec. */
export function looseTasks(tasks: TaskSummary[], stories: StorySummary[]): TaskSummary[] {
  const known = new Set(stories.map((story) => story.id));
  return tasks.filter((task) => !task.story || !known.has(task.story));
}

export const hasStories = (overview: Partial<Overview>): boolean =>
  [...(overview.specs ?? []), ...(overview.archived ?? [])].some((spec) => (spec.stories ?? []).length > 0);

/** Um aviso por spec cujas histórias não puderam ser lidas. */
export function storyNotices(overview: Partial<Overview>): ItemNotice[] {
  return [...(overview.specs ?? []), ...(overview.archived ?? [])].flatMap(({ meta, stories_error }) =>
    stories_error ? [{ tone: 'warning' as const, title: `Histórias da ${meta.id} não puderam ser lidas`, text: stories_error }] : [],
  );
}
