import type { TaskSummary } from '../../shared/api';
import { isClosedTask, STORY_STATES } from '../../shared/status';
import type { StorySummary } from '../../shared/story-api';
import type { TaskWave } from './spec-waves';

/** Um grupo da aba Tarefas: uma história ou, sem `story`, uma onda ou as tarefas sem história. */
export interface TaskGroup extends TaskWave {
  story?: StorySummary;
}

const NO_STORY_KEY = 'sem-historia';
const COLLAPSED_STATES = ['accepted', 'cancelled'];

const closedOf = (tasks: TaskSummary[]): number => tasks.filter((task) => isClosedTask(task.status)).length;

function storyGroup(story: StorySummary, tasks: TaskSummary[]): TaskGroup {
  return {
    key: story.id,
    label: `História ${story.id}: ${story.title} · ${STORY_STATES[story.state].label}`,
    tasks,
    closed: closedOf(tasks),
    startsCollapsed: COLLAPSED_STATES.includes(story.state),
    story,
  };
}

/** As tarefas da spec por história, na ordem do mapa; as que não têm história conhecida vêm no fim. */
export function storyGroups(tasks: TaskSummary[], stories: StorySummary[]): TaskGroup[] {
  const known = new Set(stories.map((story) => story.id));
  const groups = stories.map((story) => storyGroup(story, tasks.filter((task) => task.story === story.id)));
  const loose = tasks.filter((task) => !task.story || !known.has(task.story));
  if (loose.length === 0) return groups;
  const closed = closedOf(loose);
  return [...groups, { key: NO_STORY_KEY, label: 'Sem história', tasks: loose, closed, startsCollapsed: closed === loose.length }];
}
