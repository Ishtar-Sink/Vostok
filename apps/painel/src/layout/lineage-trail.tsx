import { onLinkClick } from '../shared/router';
import { LevelTag } from '../shared/work-item/level-chip';
import { Breadcrumbs } from '../ui/breadcrumbs/breadcrumbs';
import type { RenderBreadcrumbLink } from '../ui/breadcrumbs/breadcrumbs.types';
import type { LineageItem } from './lineage';

const renderLink: RenderBreadcrumbLink = (item, { className, children }) => (
  <a href={item.href} className={className} onClick={onLinkClick}>
    {children}
  </a>
);

const FULL_TRAIL_ITEMS = 5;

export function LineageTrail({ items, compact = false }: { items: readonly LineageItem[]; compact?: boolean }) {
  const withLevel = items.map((item) => (item.level ? { ...item, adornment: <LevelTag level={item.level} /> } : item));
  return <Breadcrumbs items={withLevel} renderLink={renderLink} maxItems={compact ? 2 : FULL_TRAIL_ITEMS} keepFirst={!compact} />;
}
