import { describe, expect, it } from 'vitest';
import { navItems } from '../layout/nav-items';
import { parseRoute } from './router';
import { evidenceHref, storyHref } from './work-address';

describe('endereço da história', () => {
  it('o endereço da história abre a página dela', () => {
    const route = parseRoute('/historias/SPEC-001/STO-01');
    expect(route).toEqual({ page: 'story', spec: 'SPEC-001', story: 'STO-01' });
    expect(parseRoute('/historias/SPEC-001/STO-01', '?aba=conducao')).toEqual({ page: 'story', spec: 'SPEC-001', story: 'STO-01', tab: 'conducao' });
    expect(parseRoute('/historias/SPEC-001/STO-01', '?aba=plano')).toEqual(route);
    expect(navItems(route).find((item) => item.id === 'work')?.current).toBe(true);
  });

  it('o endereço sem a história não existe', () => {
    for (const path of ['/historias', '/historias/SPEC-001', '/historias/SPEC-001/STO-01/x']) expect(parseRoute(path)).toEqual({ page: 'missing' });
  });

  it('storyHref e evidenceHref montam os endereços', () => {
    expect(storyHref('SPEC-001', 'STO-01')).toBe('/historias/SPEC-001/STO-01');
    expect(evidenceHref('SPEC-001', 'TASK-02', 'EV-03')).toBe('/tarefas/SPEC-001/TASK-02?aba=evidencias&evidencia=EV-03');
    expect(evidenceHref('QT-001', 'QT-001', 'EV-01')).toBe('/tarefas/QT-001?aba=evidencias&evidencia=EV-01');
  });
});
