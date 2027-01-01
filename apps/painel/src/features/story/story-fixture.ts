import type { StoryDetail } from '../../shared/story-api';

const PLAN_HEAD = `# Plano

## Visão geral

Entrega o relatório em partes.

## Tarefas

| ID | Título | Descrição | Tipo |
|---|---|---|---|
`;

const MAP_HEAD = `
## Histórias

A ordem das linhas é a ordem de valor.

| ID | Título | Valor | Tarefas | Depende de |
|---|---|---|---|---|
`;

const CRITERIA_HEAD = `
### Critérios das histórias

| História | Dado | Quando | Então | Testes |
|---|---|---|---|---|
`;

const PLAN_TAIL = `
## Fatos de esforço

| ID | Regras |
|---|---|
| TASK-01 | 1 |
`;

/** Plano de duas histórias, com a segunda dependente da primeira. */
export const PLAN = `${PLAN_HEAD}| TASK-01 | Montar a planilha | Monta. | tarefa |
| TASK-02 | Baixar a planilha | Baixa. | tarefa |
| TASK-03 | Escolher o horário | Escolhe. | tarefa |
${MAP_HEAD}| STO-01 | Exportar o relatório | Economiza a cópia manual | TASK-01, TASK-02 | - |
| STO-02 | Agendar a exportação | O relatório chega sozinho | TASK-03 | STO-01 |
${CRITERIA_HEAD}| STO-01 | um relatório aberto | a pessoa exporta | o arquivo é baixado | CT-01, CT-02 |
| STO-02 | um horário escolhido | o horário chega | o arquivo é enviado | CT-03 |
${PLAN_TAIL}`;

/** Plano de extensão: uma tarefa nova na STO-02, que já existe, e uma história nova. */
export const EXTENSION_PLAN = `${PLAN_HEAD}| TASK-04 | Repetir o envio | Repete. | tarefa |
| TASK-05 | Enviar por e-mail | Envia. | tarefa |
${MAP_HEAD}| STO-02 | - | - | TASK-04 | STO-01 |
| STO-03 | Enviar por e-mail | O time recebe sem pedir | TASK-05 | STO-02 |
${CRITERIA_HEAD}| STO-02 | um envio que falhou | o prazo passa | o envio é repetido | CT-04 |
| STO-03 | um endereço válido | o envio termina | a mensagem chega | CT-05 |
${PLAN_TAIL}`;

export const PLAN_WITHOUT_STORIES = `${PLAN_HEAD}| TASK-01 | Montar a planilha | Monta. | tarefa |
${PLAN_TAIL}`;

const story = (over: Partial<StoryDetail> & Pick<StoryDetail, 'id' | 'title' | 'order'>): StoryDetail => ({
  state: 'planned',
  done: 0,
  total: 1,
  depends_on: [],
  current: false,
  value: '',
  criteria: [],
  tasks: [],
  evidences: [],
  to_look: [],
  decisions: [],
  version: 'abc123',
  blockers: [],
  resume_phrase: '',
  ...over,
});

const storyTask = (id: string, title: string, status: string) => ({ id, title, status, covers: [], cancel_reason: '', executed: '', problems: '' });

/** As duas histórias do `PLAN` já criadas: a primeira aceita e a segunda em execução. */
export const STORIES: StoryDetail[] = [
  story({
    id: 'STO-01',
    title: 'Exportar o relatório',
    order: 1,
    state: 'accepted',
    done: 2,
    total: 2,
    value: 'Economiza a cópia manual',
    criteria: [{ given: 'um relatório aberto', when: 'a pessoa exporta', then: 'o arquivo é baixado', tests: [{ id: 'CT-01', evidences: [] }] }],
    tasks: [storyTask('TASK-01', 'Montar a planilha', 'done'), storyTask('TASK-02', 'Baixar a planilha', 'done')],
  }),
  story({
    id: 'STO-02',
    title: 'Agendar a exportação',
    order: 2,
    state: 'in_progress',
    current: true,
    depends_on: ['STO-01'],
    value: 'O relatório chega sozinho',
    criteria: [{ given: 'um horário escolhido', when: 'o horário chega', then: 'o arquivo é enviado', tests: [{ id: 'CT-03', evidences: [] }] }],
    tasks: [storyTask('TASK-03', 'Escolher o horário', 'in_progress')],
  }),
];
