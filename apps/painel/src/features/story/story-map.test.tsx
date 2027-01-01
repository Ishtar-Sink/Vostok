import { cleanup, render, screen, within } from '@testing-library/react';
import axe from 'axe-core';
import { afterEach, describe, expect, it } from 'vitest';
import { EXTENSION_PLAN, PLAN, PLAN_WITHOUT_STORIES, STORIES } from './story-fixture';
import { StoryMap } from './story-map';
import { mapFromDetail, mergeMaps, readPlanMap } from './story-map-data';

afterEach(cleanup);

/** O mapa como a CLI o propõe, antes de alguém preencher os textos. */
const BLANK_MAP = '## Histórias\n\n| STO-01 | - | - | TASK-01 | - |\n\n### Critérios das histórias\n\n| STO-01 | - | - | - | - |\n';

const items = () => [...screen.getByRole('list', { name: 'Histórias em ordem de valor' }).children] as HTMLElement[];

describe('readPlanMap', () => {
  it('lê as histórias, os critérios e os títulos das tarefas do plano', () => {
    expect(readPlanMap(PLAN).stories).toEqual([
      {
        id: 'STO-01',
        title: 'Exportar o relatório',
        value: 'Economiza a cópia manual',
        dependsOn: [],
        tasks: [{ id: 'TASK-01', title: 'Montar a planilha' }, { id: 'TASK-02', title: 'Baixar a planilha' }],
        criteria: [{ given: 'um relatório aberto', when: 'a pessoa exporta', then: 'o arquivo é baixado', tests: ['CT-01', 'CT-02'] }],
      },
      {
        id: 'STO-02',
        title: 'Agendar a exportação',
        value: 'O relatório chega sozinho',
        dependsOn: ['STO-01'],
        tasks: [{ id: 'TASK-03', title: 'Escolher o horário' }],
        criteria: [{ given: 'um horário escolhido', when: 'o horário chega', then: 'o arquivo é enviado', tests: ['CT-03'] }],
      },
    ]);
  });

  it('tira a seção Histórias do texto do plano', () => {
    const { rest } = readPlanMap(PLAN);
    expect(rest).not.toContain('## Histórias');
    expect(rest).not.toContain('Critérios das histórias');
    expect(rest).not.toContain('STO-01');
    for (const kept of ['## Visão geral', '| TASK-01 | Montar a planilha |', '## Fatos de esforço']) expect(rest).toContain(kept);
  });

  it('seção sem linha legível deixa o plano como veio', () => {
    const missingColumn = '## Histórias\n\n| ID | Título |\n|---|---|\n| STO-01 | Exportar |\n';
    const inCode = '## Histórias\n\n```\n| STO-01 | Exportar | Valor | TASK-01 | - |\n```\n';
    for (const markdown of [missingColumn, inCode, PLAN_WITHOUT_STORIES]) expect(readPlanMap(markdown)).toEqual({ stories: [], rest: markdown });
  });

  it('o critério ainda não preenchido fica de fora', () => {
    expect(readPlanMap(BLANK_MAP).stories).toEqual([{ id: 'STO-01', title: '', value: '', dependsOn: [], tasks: [{ id: 'TASK-01', title: '' }], criteria: [] }]);
  });

  it('a barra escapada fica dentro da célula', () => {
    const markdown = '## Histórias\n\n| STO-01 | Exportar csv\\|xlsx | Valor | TASK-01 | - |\n';
    expect(readPlanMap(markdown).stories[0].title).toBe('Exportar csv|xlsx');
  });
});

describe('mergeMaps', () => {
  it('junta a história criada com as tarefas novas da extensão', () => {
    const merged = mergeMaps(mapFromDetail(STORIES), readPlanMap(EXTENSION_PLAN).stories);
    expect(merged.map((story) => [story.id, story.title, story.state])).toEqual([
      ['STO-01', 'Exportar o relatório', 'accepted'],
      ['STO-02', 'Agendar a exportação', 'in_progress'],
      ['STO-03', 'Enviar por e-mail', undefined],
    ]);
    expect(merged[1].value).toBe('O relatório chega sozinho');
    expect(merged[1].dependsOn).toEqual(['STO-01']);
    expect(merged[1].tasks).toEqual([{ id: 'TASK-03', title: 'Escolher o horário' }, { id: 'TASK-04', title: 'Repetir o envio' }]);
    expect(merged[1].criteria.map((criterion) => criterion.tests)).toEqual([['CT-03'], ['CT-04']]);
    expect(mergeMaps(merged, merged)).toEqual(merged);
  });

  it('o critério repetido com outro teste continua no mapa', () => {
    const [saved] = mapFromDetail(STORIES);
    const again = { ...saved.criteria[0], tests: ['CT-09'] };
    const [merged] = mergeMaps([saved], [{ ...saved, criteria: [again] }]);
    expect(merged.criteria).toEqual([...saved.criteria, again]);
  });
});

describe('StoryMap', () => {
  it('o mapa mostra as histórias em ordem de valor com critérios e dependência', () => {
    render(<StoryMap spec="SPEC-001" stories={readPlanMap(PLAN).stories} hint="proposta do plano" />);
    expect(screen.getByRole('heading', { name: 'Mapa de histórias' })).toBeTruthy();
    expect(screen.getByText('proposta do plano')).toBeTruthy();
    const [first, second] = items();
    expect(items()).toHaveLength(2);
    expect(within(first).getByRole('heading', { name: 'Exportar o relatório' })).toBeTruthy();
    expect(within(first).getByText('História')).toBeTruthy();
    expect(within(first).getByText('Valor: Economiza a cópia manual')).toBeTruthy();
    expect(within(first).getByText('Dado um relatório aberto, quando a pessoa exporta, então o arquivo é baixado (CT-01, CT-02)')).toBeTruthy();
    const tasks = within(within(first).getByRole('list', { name: 'Tarefas da STO-01' })).getAllByRole('listitem');
    expect(tasks.map((task) => task.textContent)).toEqual(['TASK-01Montar a planilha', 'TASK-02Baixar a planilha']);
    expect(within(first).queryByText(/Depende de/)).toBeNull();
    expect(within(second).getByText('Depende de STO-01')).toBeTruthy();
  });

  it('a história ainda sem título diz isso no lugar dele', () => {
    render(<StoryMap spec="SPEC-001" stories={readPlanMap(BLANK_MAP).stories} hint="proposta do plano" />);
    expect(within(items()[0]).getByRole('heading', { name: 'Ainda sem título' })).toBeTruthy();
    expect(screen.queryByText(/^Dado/)).toBeNull();
  });

  it('as crases de código não aparecem no mapa', () => {
    const [story] = mapFromDetail(STORIES);
    const criterion = { given: 'o `arquivo`', when: 'roda `exportar`', then: 'baixa', tests: [] };
    render(<StoryMap spec="SPEC-001" stories={[{ ...story, title: 'Usar `exportar`', value: 'Menos `cópia`', criteria: [criterion] }]} hint="proposta do plano" />);
    expect(screen.getByRole('heading', { name: 'Usar exportar' })).toBeTruthy();
    expect(screen.getByText('Valor: Menos cópia')).toBeTruthy();
    expect(screen.getByText('Dado o arquivo, quando roda exportar, então baixa')).toBeTruthy();
  });

  it('a história criada mostra o estado escrito', () => {
    render(<StoryMap spec="SPEC-001" stories={mapFromDetail(STORIES)} hint="aprovado com o plano" />);
    expect(items().map((item) => within(item).getByText(/^(aceita|em execução)$/).textContent)).toEqual(['aceita', 'em execução']);
  });

  it('a história criada leva à página dela no mapa', () => {
    render(<StoryMap spec="SPEC-001" stories={mergeMaps(mapFromDetail(STORIES), readPlanMap(EXTENSION_PLAN).stories)} hint="proposta do plano" />);
    expect(screen.getAllByRole('link').map((link) => [link.textContent, link.getAttribute('href')])).toEqual([
      ['Exportar o relatório', '/historias/SPEC-001/STO-01'],
      ['Agendar a exportação', '/historias/SPEC-001/STO-02'],
    ]);
    expect(screen.getByRole('heading', { name: 'Enviar por e-mail' })).toBeTruthy();
  });

  it('o mapa não tem violações no axe', async () => {
    const { container } = render(<StoryMap spec="SPEC-001" stories={mapFromDetail(STORIES)} hint="aprovado com o plano" />);
    const result = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(result.violations.map((violation) => violation.id)).toEqual([]);
  });
});
