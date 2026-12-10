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

export function LineageTrail({ items }: { items: readonly LineageItem[] }) {
  const withLevel = items.map((item) => (item.level ? { ...item, adornment: <LevelTag level={item.level} /> } : item));
  return <Breadcrumbs items={withLevel} renderLink={renderLink} />;
}
