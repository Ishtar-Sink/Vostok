import { Callout } from '../../ui/callout/callout';
import type { CalloutTone } from '../../ui/callout/callout.types';

export interface ItemNotice { tone: CalloutTone; title: string; text: string }

/** Avisos acima da faixa do item, só os que existem. */
export function ItemNotices({ notices }: { notices: readonly ItemNotice[] }) {
  if (notices.length === 0) return null;
  return (
    <>
      {notices.map((notice) => <Callout key={notice.title} tone={notice.tone} title={notice.title}>{notice.text}</Callout>)}
    </>
  );
}
