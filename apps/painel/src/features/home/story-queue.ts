import type { OpenSpec } from '../../shared/api';
import { storyHref } from '../../shared/work-address';
import { awaitingAccept } from '../work/work-stories';
import type { WaitingItem } from './pending-queues';

export const ACCEPT_STORY = 'Aceitar história';

/** Uma linha por história pronta para o aceite. */
export function storyItems(specs: OpenSpec[]): WaitingItem[] {
  return specs.flatMap(({ meta, stories = [] }) =>
    awaitingAccept(stories).map((story) => ({
      key: `${meta.id}/${story.id}:${ACCEPT_STORY}`,
      verb: 'approve',
      action: ACCEPT_STORY,
      level: 'story',
      itemId: `${meta.id} · ${story.id}`,
      title: story.title,
      href: storyHref(meta.id, story.id),
    })),
  );
}
