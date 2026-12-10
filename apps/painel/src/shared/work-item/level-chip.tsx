import { BookMarked, Folder, SquareCheck } from 'lucide-react';
import { BookOpenIcon, FileIcon } from '../../ui';
import { createIcon } from '../../ui/icons/icon';
import styles from './level-chip.module.css';

const FolderIcon = createIcon(Folder, 'FolderIcon');
const SquareCheckIcon = createIcon(SquareCheck, 'SquareCheckIcon');
const RepoIcon = createIcon(BookMarked, 'RepoIcon');

export type LevelId = 'repo' | 'project' | 'spec' | 'story' | 'task';

export const LEVELS: Record<LevelId, { label: string; Icon: typeof FolderIcon }> = {
  repo: { label: 'Repositório', Icon: RepoIcon },
  project: { label: 'Projeto', Icon: FolderIcon },
  spec: { label: 'Spec', Icon: FileIcon },
  story: { label: 'História', Icon: BookOpenIcon },
  task: { label: 'Tarefa', Icon: SquareCheckIcon },
};

/** Nível de uma tarefa pelo tipo dela: história ou tarefa. */
export function taskLevel(type: string): LevelId {
  return type === 'historia' ? 'story' : 'task';
}

/** Ícone e palavra do nível, sem moldura: árvore e trilha. */
export function LevelTag({ level }: { level: LevelId }) {
  const { label, Icon } = LEVELS[level];
  return (
    <span className={styles.levelTag}>
      <Icon size={16} />
      {label}
    </span>
  );
}

/** Pílula com o ícone e a palavra do nível. */
export function LevelChip({ level }: { level: LevelId }) {
  const { label, Icon } = LEVELS[level];
  return (
    <span className={styles.levelChip}>
      <Icon size={16} />
      {label}
    </span>
  );
}
