import type { QuickTask } from '../../shared/api-quick';
import { task } from './work-fixture';

export const quickTask = (id: string, status: string, over: Partial<QuickTask> = {}): QuickTask => ({
  id,
  title: `Avulsa ${id}`,
  status,
  promoted_to: null,
  archived: false,
  progress: task(id, status, { wave: '' }),
  ...over,
});

export const avulsas: QuickTask[] = [
  quickTask('QT-001', 'in_progress'),
  quickTask('QT-002', 'promoted', { promoted_to: 'SPEC-002' }),
  quickTask('QT-003', 'done', { archived: true }),
  quickTask('QT-004', 'pending'),
];
