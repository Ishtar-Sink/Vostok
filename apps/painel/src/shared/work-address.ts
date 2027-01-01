export const WORK_VIEWS = ['arvore', 'lista', 'quadro'] as const;
export const WORK_LEVELS = ['specs', 'historias', 'tarefas'] as const;
export const WORK_STATES = ['andamento', 'rascunhos', 'arquivadas', 'todas'] as const;

export type WorkView = (typeof WORK_VIEWS)[number];
export type WorkLevel = (typeof WORK_LEVELS)[number];
export type WorkState = (typeof WORK_STATES)[number];

/** Os filtros do Trabalho, guardados no endereço `/trabalho`. */
export interface WorkParams {
  view: WorkView;
  level: WorkLevel;
  state: WorkState;
  pending: boolean;
  search: string;
}

export const DEFAULT_WORK_PARAMS: WorkParams = { view: 'arvore', level: 'specs', state: 'andamento', pending: false, search: '' };

/** Onde a conferência em tela cheia começa; vazio começa pela fila inteira. */
export interface ConferenceEntry {
  spec: string | null;
  task: string | null;
  evidence: string | null;
  /** Presente só na lista "Para olhar depois". */
  later?: true;
}

const WORK_PATH = '/trabalho';
const CONFERENCE_PATH = '/conferir';
const PENDING_ON = '1';
const LIST_PARAM = 'lista';
const LATER_LIST = 'depois';

function oneOf<T extends string>(options: readonly T[], value: string | null, fallback: T): T {
  return options.find((option) => option === value) ?? fallback;
}

function withQuery(path: string, query: URLSearchParams): string {
  const text = query.toString();
  return text ? `${path}?${text}` : path;
}

/** Lê os filtros do `search` do endereço; o valor desconhecido volta ao padrão. */
export function parseWorkParams(search: string): WorkParams {
  const query = new URLSearchParams(search);
  return {
    view: oneOf(WORK_VIEWS, query.get('vista'), DEFAULT_WORK_PARAMS.view),
    level: oneOf(WORK_LEVELS, query.get('nivel'), DEFAULT_WORK_PARAMS.level),
    state: oneOf(WORK_STATES, query.get('estado'), DEFAULT_WORK_PARAMS.state),
    pending: query.get('pendencia') === PENDING_ON,
    search: (query.get('busca') ?? '').trim(),
  };
}

/** Endereço do Trabalho com os filtros dados; o que é igual ao padrão não entra no endereço. */
export function workHref(overrides: Partial<WorkParams> = {}): string {
  const params = { ...DEFAULT_WORK_PARAMS, ...overrides };
  const query = new URLSearchParams();
  if (params.view !== DEFAULT_WORK_PARAMS.view) query.set('vista', params.view);
  if (params.level !== DEFAULT_WORK_PARAMS.level) query.set('nivel', params.level);
  if (params.state !== DEFAULT_WORK_PARAMS.state) query.set('estado', params.state);
  if (params.pending) query.set('pendencia', PENDING_ON);
  if (params.search.trim()) query.set('busca', params.search.trim());
  return withQuery(WORK_PATH, query);
}

/** A tarefa só vale com a spec, e a evidência só vale com a tarefa. */
function normalized({ spec, task, evidence, later }: Partial<ConferenceEntry>): ConferenceEntry {
  const validSpec = spec || null;
  const validTask = validSpec ? task || null : null;
  const entry = { spec: validSpec, task: validTask, evidence: validTask ? evidence || null : null };
  return later ? { ...entry, later } : entry;
}

export function parseConferenceEntry(search: string): ConferenceEntry {
  const query = new URLSearchParams(search);
  return normalized({
    spec: query.get('spec'),
    task: query.get('tarefa'),
    evidence: query.get('evidencia'),
    later: query.get(LIST_PARAM) === LATER_LIST ? true : undefined,
  });
}

export function conferenceHref(entry: Partial<ConferenceEntry> = {}): string {
  const { spec, task, evidence, later } = normalized(entry);
  const query = new URLSearchParams();
  if (later) query.set(LIST_PARAM, LATER_LIST);
  if (spec) query.set('spec', spec);
  if (task) query.set('tarefa', task);
  if (evidence) query.set('evidencia', evidence);
  return withQuery(CONFERENCE_PATH, query);
}

/** Na tarefa avulsa a API repete o ID no lugar da spec. */
export function taskPath(spec: string, task: string): string {
  const id = encodeURIComponent(task);
  return spec === task ? `/tarefas/${id}` : `/tarefas/${encodeURIComponent(spec)}/${id}`;
}

export function subtaskHref(spec: string, task: string, subtask: string): string {
  return `${taskPath(spec, task)}/${encodeURIComponent(subtask)}`;
}

/** Endereço da tarefa com a evidência aberta. */
export function evidenceHref(spec: string, task: string, id: string): string {
  return withQuery(taskPath(spec, task), new URLSearchParams({ aba: 'evidencias', evidencia: id }));
}

export function storyHref(spec: string, story: string): string {
  return `/historias/${encodeURIComponent(spec)}/${encodeURIComponent(story)}`;
}

export function taskLabel(spec: string, task: string): string {
  return spec === task ? task : `${spec} · ${task}`;
}
