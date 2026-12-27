import { describe, expect, it } from 'vitest';
import { defaultTab, ITEM_TABS, knownTab, tabHref } from './item-tabs';

describe('abas dos itens', () => {
  it('lista as abas de cada nível na ordem da página', () => {
    expect(ITEM_TABS.project).toEqual(['specs', 'documento', 'pendencias', 'conducao', 'dados']);
    expect(ITEM_TABS.spec).toEqual(['tarefas', 'documento', 'plano', 'evidencias', 'conducao', 'dados']);
    expect(ITEM_TABS.task).toEqual(['resumo', 'entrega', 'evidencias', 'mudancas', 'agente', 'conducao', 'dados']);
  });

  it('só reconhece a aba do próprio nível', () => {
    expect(knownTab('spec', 'plano')).toBe('plano');
    expect(knownTab('spec', 'mudancas')).toBeNull();
    expect(knownTab('task', null)).toBeNull();
    expect(knownTab('project', 'Specs')).toBeNull();
  });

  it('escolhe a aba padrão de cada nível', () => {
    expect(defaultTab('project')).toBe('specs');
    expect(defaultTab('spec', { hasTasks: true })).toBe('tarefas');
    expect(defaultTab('spec', { hasTasks: false })).toBe('documento');
    expect(defaultTab('spec')).toBe('documento');
    expect(defaultTab('task', { awaitsReview: true })).toBe('evidencias');
    expect(defaultTab('task')).toBe('resumo');
  });

  it('não põe a aba padrão no endereço', () => {
    expect(tabHref('/specs/SPEC-117', 'tarefas', 'tarefas')).toBe('/specs/SPEC-117');
    expect(tabHref('/specs/SPEC-117', 'evidencias', 'tarefas')).toBe('/specs/SPEC-117?aba=evidencias');
  });
});
