import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ConferenceProgress } from './conference-progress';
import styles from './conference-progress.module.css';
import { itemKey, sessionOf, type Decision } from './conference-queue';

afterEach(cleanup);

const ev = (id: string) => ({ id, title: id, type: 'log' as const, notes: {}, hash: 'h1' });
const task = (id: string, ids: string[]) => ({ spec: 'SPEC-001', spec_title: 'Painel', task: id, task_title: 'Casca', evidences: ids.map(ev) });
const SESSION = sessionOf({ total: 3, tasks: [task('TASK-01', ['EV-01', 'EV-02']), task('TASK-02', ['EV-01'])] }, { spec: null, task: null, evidence: null });

function show(decided: number) {
  const decisions = new Map<string, Decision>(SESSION.items.slice(0, decided).map((item) => [itemKey(item), 'aceita']));
  render(<ConferenceProgress session={SESSION} index={0} decisions={decisions} />);
}

it('o topo mostra Conferência, a posição em tom suave e as decididas num selo', () => {
  show(1);
  expect(screen.getByText('Conferência').tagName).toBe('B');
  expect(screen.getByText('1 de 3 · TASK-01: 1 de 2').className).toContain(styles.position);
  const decided = screen.getByText('1 de 3 decididas');
  expect(decided.className).toMatch(/neutral/);
  expect(decided.getAttribute('aria-live')).toBe('polite');
});

it('o selo fica verde quando todas foram decididas', () => {
  show(3);
  expect(screen.getByText('3 de 3 decididas').className).toMatch(/success/);
});
