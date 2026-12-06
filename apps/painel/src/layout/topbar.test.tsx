import { cleanup, render, screen } from '@testing-library/preact';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Topbar } from './topbar';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe('Topbar', () => {
  it('mostra Ao vivo sem o sino de notificações', () => {
    render(<Topbar route={{ page: 'dashboard' }} connected drawer={false} open={false} onToggle={() => {}} />);
    expect(screen.getByRole('status').textContent).toContain('Ao vivo');
    expect(screen.queryByRole('button', { name: /^Notificações/ })).toBeNull();
  });

  it('leva a migalha da tarefa ao quadro filtrado pela spec', () => {
    render(<Topbar route={{ page: 'task', spec: 'SPEC-001', task: 'TASK-02' }} connected drawer={false} open={false} onToggle={() => {}} />);
    expect(screen.getByRole('link', { name: 'SPEC-001' }).getAttribute('href')).toBe('/tarefas?spec=SPEC-001');
    expect(screen.getByRole('link', { name: 'Tarefas' }).getAttribute('href')).toBe('/tarefas');
  });

  it('mostra as migalhas do projeto', () => {
    const { unmount } = render(<Topbar route={{ page: 'projects' }} connected drawer={false} open={false} onToggle={() => {}} />);
    expect(screen.getByRole('navigation', { name: 'Trilha' }).textContent).toBe('Projetos');
    unmount();
    render(<Topbar route={{ page: 'project', id: 'PRJ-001' }} connected drawer={false} open={false} onToggle={() => {}} />);
    expect(screen.getByRole('link', { name: 'Projetos' }).getAttribute('href')).toBe('/projetos');
    expect(screen.getByText('PRJ-001')).toBeTruthy();
  });

  it('mostra a migalha Configurações na página de configurações', () => {
    render(<Topbar route={{ page: 'settings' }} connected drawer={false} open={false} onToggle={() => {}} />);
    const trail = screen.getByRole('navigation', { name: 'Trilha' });
    expect(trail.textContent).toBe('Configurações');
    expect(trail.textContent).not.toContain('Não encontrada');
  });
});
