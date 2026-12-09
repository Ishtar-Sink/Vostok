import { describe, expect, it } from 'vitest';
import { BOARD_SECTIONS, countedTasks, isClosedTask, statusLabel } from './status';

describe('tarefa fechada', () => {
  it('conta concluída e cancelada como fechadas', () => {
    expect(isClosedTask('done')).toBe(true);
    expect(isClosedTask('cancelled')).toBe(true);
    for (const status of ['approved', 'blocked', 'pending']) expect(isClosedTask(status)).toBe(false);
  });

  it('tira as canceladas da contagem', () => {
    expect(countedTasks([{ status: 'done' }, { status: 'cancelled' }, { status: 'pending' }]).map((task) => task.status)).toEqual(['done', 'pending']);
  });

  it('tem a raia Canceladas no fim do quadro', () => {
    expect(BOARD_SECTIONS[BOARD_SECTIONS.length - 1]).toEqual({ id: 'cancelled', label: 'Canceladas', statuses: ['cancelled'] });
    expect(statusLabel('cancelled')).toBe('cancelada');
  });
});
