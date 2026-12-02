import { cleanup, render, screen, within } from '@testing-library/preact';
import { afterEach, describe, expect, it } from 'vitest';
import type { AutonomyDecision, SpecAutonomy } from '../../shared/api';
import { AutonomyPanel } from './autonomy-panel';

afterEach(cleanup);

const autonomy = (over: Partial<SpecAutonomy> = {}): SpecAutonomy => ({
  desde: 'planned',
  ate: 'implemented',
  motivo: 'conduz até a implementação',
  data: '2026-12-01T12:00:00Z',
  regra: 'abc123',
  revogado: '',
  ...over,
});
const decision = (over: Partial<AutonomyDecision> = {}): AutonomyDecision => ({
  number: '1',
  date: '2026-12-01T12:10:00Z',
  stage: 'approve-plan',
  decision: 'Aprovou o plano',
  checks: 'C1,C2,C3,C4,C5,C6',
  source: 'RF-08',
  ...over,
});
const two = [decision(), decision({ number: '2', stage: 'execute-task', decision: 'Executou a tarefa', source: '"pode seguir"' })];

describe('AutonomyPanel', () => {
  it('sem aval e sem decisões não mostra nada', () => {
    const { container } = render(<AutonomyPanel status="planned" autonomy={null} decisions={[]} />);
    expect(container.innerHTML).toBe('');
  });

  it('mostra o estado ativo com desde e até', () => {
    render(<AutonomyPanel status="planned" autonomy={autonomy()} decisions={[]} />);
    expect(screen.getByText('Condução autônoma')).toBeTruthy();
    expect(screen.getByText('Ativa')).toBeTruthy();
    expect(screen.getByText('Desde').nextElementSibling?.textContent).toBe('planejada');
    expect(screen.getByText('Até').nextElementSibling?.textContent).toBe('implementada');
    expect(screen.getByText('conduz até a implementação')).toBeTruthy();
    expect(screen.getByText('01/12/2026')).toBeTruthy();
  });

  it('ao chegar ao até mostra encerrada', () => {
    render(<AutonomyPanel status="implemented" autonomy={autonomy()} decisions={[]} />);
    expect(screen.getByText('Encerrada')).toBeTruthy();
    expect(screen.queryByText('Ativa')).toBeNull();
  });

  it('com revogado mostra revogada', () => {
    render(<AutonomyPanel status="planned" autonomy={autonomy({ revogado: '2026-12-01T13:00:00Z' })} decisions={[]} />);
    expect(screen.getByText('Revogada')).toBeTruthy();
  });

  it('lista as decisões com etapa, data, checagens e fonte', () => {
    render(<AutonomyPanel status="planned" autonomy={autonomy()} decisions={two} />);
    const items = within(screen.getByRole('list', { name: 'Decisões registradas' })).getAllByRole('listitem');
    expect(items).toHaveLength(2);
    expect(items[0].textContent).toContain('#1');
    expect(items[0].textContent).toContain('approve-plan');
    expect(items[0].textContent).toContain('01/12/2026');
    expect(items[0].textContent).toContain('Aprovou o plano');
    expect(items[0].textContent).toContain('C1,C2,C3,C4,C5,C6');
    expect(items[0].textContent).toContain('Fonte: RF-08');
    expect(items[1].textContent).toContain('Fonte: "pode seguir"');
  });

  it('decisão sem fonte mostra fonte não informada', () => {
    render(<AutonomyPanel status="planned" autonomy={autonomy()} decisions={[decision({ source: '' })]} />);
    expect(screen.getByText('Fonte: não informada')).toBeTruthy();
  });

  it('sem decisões mostra a frase de vazio', () => {
    render(<AutonomyPanel status="planned" autonomy={autonomy()} decisions={[]} />);
    expect(screen.getByText('Nenhuma decisão registrada.')).toBeTruthy();
  });

  it('texto com marcação HTML aparece como texto', () => {
    const { container } = render(<AutonomyPanel status="planned" autonomy={autonomy()} decisions={[decision({ decision: '<b>x</b>' })]} />);
    expect(container.querySelector('b')).toBeNull();
    expect(screen.getByText('<b>x</b>')).toBeTruthy();
  });

  it('não tem botões nem campos', () => {
    const { container } = render(<AutonomyPanel status="planned" autonomy={autonomy()} decisions={two} />);
    expect(container.querySelector('button, input, select, textarea')).toBeNull();
  });
});
