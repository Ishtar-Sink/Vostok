import { ItemCard, ItemCardSection } from '../../shared/item-page/item-card';
import { LevelChip } from '../../shared/work-item/level-chip';
import { StoryBadge } from '../../shared/work-item/status-badge';
import type { MapStory } from './story-map-data';
import styles from './story-map.module.css';

const NO_TITLE = 'Ainda sem título';

const withoutCodeMarks = (text: string): string => text.replace(/`/g, '');

function criterionText({ given, when, then, tests }: MapStory['criteria'][number]): string {
  const proof = tests.length > 0 ? ` (${tests.join(', ')})` : '';
  return withoutCodeMarks(`Dado ${given}, quando ${when}, então ${then}${proof}`);
}

function StoryItem({ story }: { story: MapStory }) {
  return (
    <li className={styles.story}>
      <div className={styles.head}>
        <LevelChip level="story" />
        <span className={styles.id}>{story.id}</span>
        <h3 className={styles.title}>{withoutCodeMarks(story.title) || NO_TITLE}</h3>
        {story.state ? <StoryBadge state={story.state} /> : null}
      </div>
      {story.value ? <p className={styles.line}>{withoutCodeMarks(`Valor: ${story.value}`)}</p> : null}
      {story.dependsOn.length > 0 ? <p className={styles.line}>{`Depende de ${story.dependsOn.join(', ')}`}</p> : null}
      <ul aria-label={`Tarefas da ${story.id}`} className={styles.tasks}>
        {story.tasks.map((task) => (
          <li key={task.id}>
            <span className={styles.id}>{task.id}</span>
            {task.title ? <span>{withoutCodeMarks(task.title)}</span> : null}
          </li>
        ))}
      </ul>
      {story.criteria.length > 0 ? (
        <ul aria-label={`Critérios da ${story.id}`} className={styles.criteria}>
          {story.criteria.map(criterionText).map((text) => <li key={text}>{text}</li>)}
        </ul>
      ) : null}
    </li>
  );
}

/** As histórias em ordem de valor; `hint` diz de onde o mapa veio. */
export function StoryMap({ stories, hint }: { stories: MapStory[]; hint: string }) {
  return (
    <ItemCard>
      <ItemCardSection title="Mapa de histórias" hint={hint}>
        <ol aria-label="Histórias em ordem de valor" className={styles.map}>
          {stories.map((story) => <StoryItem key={story.id} story={story} />)}
        </ol>
      </ItemCardSection>
    </ItemCard>
  );
}
