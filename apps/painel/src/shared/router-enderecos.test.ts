import { describe, expect, it } from 'vitest';
import { lineageItems } from '../layout/lineage';
import { navItems } from '../layout/nav-items';
import { parseRoute, redirectOf, type Route } from './router';

const ENDERECOS: Array<[string, Route]> = [
  ['/', { page: 'dashboard' }],
  ['/projetos', { page: 'projects' }],
  ['/projetos/PRJ-001', { page: 'project', id: 'PRJ-001' }],
  ['/specs', { page: 'specs' }],
  ['/specs/SPEC-029', { page: 'spec', id: 'SPEC-029', view: 'documento' }],
  ['/specs/SPEC-029/documento', { page: 'spec', id: 'SPEC-029', view: 'documento' }],
  ['/specs/SPEC-029/plano', { page: 'spec', id: 'SPEC-029', view: 'plano' }],
  ['/specs/SPEC-029/quadro', { page: 'tasks' }],
  ['/planos/SPEC-029', { page: 'spec', id: 'SPEC-029', view: 'plano' }],
  ['/tarefas', { page: 'tasks' }],
  ['/tarefas/SPEC-029/TASK-03', { page: 'task', spec: 'SPEC-029', task: 'TASK-03' }],
  ['/documentos', { page: 'documents' }],
  ['/configuracoes', { page: 'settings' }],
  ['/configuracoes/', { page: 'settings' }],
];

describe('endereços aceitos hoje', () => {
  it.each(ENDERECOS)('cada endereço aceito hoje abre a tela equivalente: %s', (pathname, route) => {
    expect(parseRoute(pathname)).toEqual(route);
  });

  it('o quadro antigo da spec redireciona para o Trabalho', () => {
    expect(redirectOf('/specs/SPEC-029/quadro')).toBe('/trabalho?vista=quadro&nivel=tarefas&busca=SPEC-029');
  });

  it.each([
    ['/projetos', '/trabalho'],
    ['/specs', '/trabalho?vista=lista'],
    ['/tarefas', '/trabalho?vista=quadro&nivel=tarefas'],
  ])('cada endereço de lista antigo cai no /trabalho: %s', (pathname, target) => {
    expect(redirectOf(pathname)).toBe(target);
    expect(parseRoute(target.split('?')[0] ?? '').page).toBe('work');
  });

  it.each([
    ['/', 'home', 'Início'],
    ['/projetos', 'work', 'Trabalho'],
    ['/specs/SPEC-029/plano', 'work', 'Plano'],
    ['/tarefas/SPEC-029/TASK-03', 'work', 'TASK-03'],
  ])('cada endereço antigo marca o menu e a trilha da tela equivalente: %s', (pathname, menu, last) => {
    const route = parseRoute(pathname);
    expect(navItems(route).filter((item) => item.current).map((item) => item.id)).toEqual([menu]);
    expect(lineageItems(route, []).at(-1)?.label).toBe(last);
  });
});
