import type { StoryDetail, StoryState } from '../../shared/story-api';

interface MapTask {
  id: string;
  title: string;
}

interface MapCriterion {
  given: string;
  when: string;
  then: string;
  tests: string[];
}

export interface MapStory {
  id: string;
  title: string;
  value: string;
  dependsOn: string[];
  tasks: MapTask[];
  criteria: MapCriterion[];
  /** Ausente na história que o plano ainda só propõe. */
  state?: StoryState;
}

interface PlanLine {
  text: string;
  section: string;
  part: string;
  /** Linha de bloco de código, que não conta como tabela nem título. */
  fenced: boolean;
}

const STORIES_SECTION = 'Histórias';
const CRITERIA_PART = 'Critérios das histórias';
const TASKS_SECTION = 'Tarefas';
const COLUMNS = 5;
const EMPTY_CELL = '-';
const STORY_ID = /^STO-\d+$/;
const TASK_ID = /^TASK-\d+$/;

function planLines(markdown: string): PlanLine[] {
  let section = '';
  let part = '';
  let fenced = false;
  return markdown.split('\n').map((text) => {
    const isFence = text.trimStart().startsWith('```');
    if (isFence) fenced = !fenced;
    const inCode = fenced || isFence;
    if (!inCode && text.startsWith('## ')) {
      section = text.slice(3).trim();
      part = '';
    }
    if (!inCode && text.startsWith('### ')) part = text.slice(4).trim();
    return { text, section, part, fenced: inCode };
  });
}

/** As células da linha de tabela; a barra escapada é texto, e `-` vale vazio. */
function cellsOf(text: string): string[] {
  const cells = text.trim().split(/(?<!\\)\|/).slice(1, -1);
  return cells.map((cell) => cell.trim().replace(/\\\|/g, '|')).map((cell) => (cell === EMPTY_CELL ? '' : cell));
}

/** As linhas de uma tabela do plano, pelo lugar dela e pelo formato do ID. */
function tableRows(lines: PlanLine[], place: { section: string; part: string }, id: RegExp): string[][] {
  return lines
    .filter((line) => !line.fenced && line.section === place.section && line.part === place.part && line.text.trimStart().startsWith('|'))
    .map((line) => cellsOf(line.text))
    .filter((cells) => id.test(cells[0] ?? ''));
}

const listOf = (cell: string): string[] => cell.split(',').map((id) => id.trim()).filter((id) => id !== '');

/** O mapa escrito no plano e o plano sem ele; sem história legível, o plano volta inteiro. */
export function readPlanMap(markdown: string): { stories: MapStory[]; rest: string } {
  const lines = planLines(markdown);
  const titles = new Map(tableRows(lines, { section: TASKS_SECTION, part: '' }, TASK_ID).map(([id, title = '']) => [id, title]));
  const criteria = tableRows(lines, { section: STORIES_SECTION, part: CRITERIA_PART }, STORY_ID)
    .filter((cells) => cells.length === COLUMNS)
    .filter(([, given, when, then]) => given || when || then);
  const stories = tableRows(lines, { section: STORIES_SECTION, part: '' }, STORY_ID)
    .filter((cells) => cells.length === COLUMNS)
    .map(([id, title, value, tasks, depends]) => ({
      id,
      title,
      value,
      dependsOn: listOf(depends),
      tasks: listOf(tasks).map((task) => ({ id: task, title: titles.get(task) ?? '' })),
      criteria: criteria.filter(([story]) => story === id).map(([, given, when, then, tests]) => ({ given, when, then, tests: listOf(tests) })),
    }));
  if (stories.length === 0) return { stories, rest: markdown };
  const rest = lines.filter((line) => line.section !== STORIES_SECTION).map((line) => line.text);
  return { stories, rest: rest.join('\n') };
}

/** O mapa das histórias já criadas, como a API o entrega. */
export function mapFromDetail(stories: StoryDetail[]): MapStory[] {
  return stories.map(({ id, title, value, state, depends_on, tasks, criteria }) => ({
    id,
    title,
    value,
    state,
    dependsOn: depends_on,
    tasks: tasks.map((task) => ({ id: task.id, title: task.title })),
    criteria: criteria.map(({ given, when, then, tests }) => ({ given, when, then, tests: tests.map((test) => test.id) })),
  }));
}

function joined<T>(saved: T[], added: T[], keyOf: (item: T) => string): T[] {
  const known = new Set(saved.map(keyOf));
  return [...saved, ...added.filter((item) => !known.has(keyOf(item)))];
}

/** As histórias criadas com o que o plano de extensão acrescenta a elas, seguidas das novas. */
export function mergeMaps(saved: MapStory[], proposed: MapStory[]): MapStory[] {
  const known = new Set(saved.map((story) => story.id));
  const extended = saved.map((story) => {
    const added = proposed.find((item) => item.id === story.id);
    if (!added) return story;
    return {
      ...story,
      title: added.title || story.title,
      value: added.value || story.value,
      dependsOn: joined(story.dependsOn, added.dependsOn, (id) => id),
      tasks: joined(story.tasks, added.tasks, (task) => task.id),
      criteria: joined(story.criteria, added.criteria, ({ given, when, then, tests }) => [given, when, then, ...tests].join('\n')),
    };
  });
  return [...extended, ...proposed.filter((story) => !known.has(story.id))];
}
