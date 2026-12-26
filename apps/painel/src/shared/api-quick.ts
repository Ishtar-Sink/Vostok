import type { Overview, TaskDetail, TaskSummary } from './api';

export interface QuickTask {
  id: string;
  title: string;
  status: string;
  promoted_to: string | null;
  archived: boolean;
  progress: TaskSummary;
}

export interface OverviewWithQuick extends Overview {
  /** Ausente numa CLI anterior à SPEC-108. */
  avulsas?: QuickTask[];
}

export type QuickTaskDetail = Omit<TaskDetail, 'spec'> & { spec: null };
