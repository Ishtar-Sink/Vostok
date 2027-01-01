import type { StorySummary } from '../../shared/story-api';
import { LevelChip } from '../../shared/work-item/level-chip';
import { StoryBadge } from '../../shared/work-item/status-badge';
import styles from './spec-tasks.module.css';

/** Cabeçalho do grupo de uma história: marca, ID, título e estado. */
export function StoryGroupHeader({ story }: { story: StorySummary }) {
  return (
    <span className={styles.storyHead}>
      <LevelChip level="story" />
      <span className={styles.storyId}>{story.id}</span>
      <span className={styles.storyTitle}>{story.title}</span>
      <StoryBadge state={story.state} />
    </span>
  );
}
