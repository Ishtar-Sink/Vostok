import type { SpecDetail, TaskSummary } from '../../shared/api';
import type { StoryDetail, StoryTask } from '../../shared/story-api';

export const RESUME = 'continue a condução da SPEC-001';

export const storyTask = (id: string, title: string, over: Partial<StoryTask> = {}): StoryTask => ({ id, title, status: 'done', covers: [], cancel_reason: '', executed: '', problems: '', ...over });

/** História pronta para o aceite, com um print que só a máquina aprovou e uma recusa antiga. */
export const READY: StoryDetail = {
  id: 'STO-01',
  title: 'Exportar o relatório',
  state: 'ready',
  order: 1,
  done: 2,
  total: 2,
  depends_on: [],
  current: true,
  value: 'Economiza a cópia manual dos números',
  criteria: [
    {
      given: 'um relatório aberto',
      when: 'a pessoa chama `exportar`',
      then: 'a planilha é baixada',
      tests: [
        { id: 'CT-01', evidences: [{ task: 'TASK-01', id: 'EV-01' }, { task: 'TASK-02', id: 'EV-02' }] },
        { id: 'CT-02', evidences: [] },
      ],
    },
  ],
  tasks: [storyTask('TASK-01', 'Montar a planilha'), storyTask('TASK-02', 'Baixar a planilha'), storyTask('TASK-03', 'Mandar por fax', { status: 'cancelled', cancel_reason: 'ninguém usa mais' })],
  evidences: [
    { task: 'TASK-01', id: 'EV-01', file: 'saida.txt', title: 'Testes da planilha', kind: 'log', covers: ['CT-01'], situation: 'accepted' },
    { task: 'TASK-02', id: 'EV-02', file: 'tela.png', title: 'Tela com a planilha', kind: 'print', covers: ['CT-01'], situation: 'unseen' },
  ],
  to_look: [{ task: 'TASK-02', id: 'EV-02', title: 'Tela com a planilha' }],
  decisions: [
    { result: 'accepted', at: '2026-01-05', version: 'v1', origin: 'painel', words: '', tasks: [] },
    { result: 'voided', at: '2026-01-06', version: 'v1', origin: '', words: '', tasks: [] },
    { result: 'rejected', at: '2026-01-07', version: 'v1', origin: 'chat', words: 'falta o total do mês', tasks: ['TASK-02'] },
  ],
  version: 'v2',
  blockers: [],
  resume_phrase: RESUME,
};

/** A história seguinte, que espera o aceite da primeira. */
export const HELD: StoryDetail = {
  ...READY,
  id: 'STO-02',
  title: 'Agendar a exportação',
  state: 'held',
  order: 2,
  done: 0,
  total: 1,
  depends_on: ['STO-01'],
  current: false,
  criteria: [],
  tasks: [storyTask('TASK-04', 'Escolher o horário', { status: 'approved' })],
  evidences: [],
  to_look: [],
  decisions: [],
};

const summary = ({ id, title, status, covers }: StoryTask, story: string): TaskSummary => ({
  id,
  title,
  status,
  story,
  wave: '1',
  profile: 'padrao',
  persona: '',
  model: '',
  depends_on: '',
  covers: `[${covers.join(', ')}]`,
  type: 'tarefa',
  description: '',
});

/** A resposta de `GET /api/specs/SPEC-001` com as histórias dadas. */
export const specDetail = (stories: StoryDetail[] = [READY, HELD], over: Partial<SpecDetail> = {}): SpecDetail => ({
  meta: { id: 'SPEC-001', title: 'Relatório mensal', status: 'planned', type: 'feature', author: '', created_at: '', updated_at: '', refined_at: '', approved_at: '', adjustments: '' },
  path: 'p.md',
  plan: false,
  plan_outdated: false,
  markdown: '',
  tasks: stories.flatMap((story) => story.tasks.map((task) => summary(task, story.id))),
  stories,
  ...over,
});
