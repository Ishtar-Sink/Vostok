import { onLinkClick } from '../shared/router';
import { Breadcrumbs } from '../ui/breadcrumbs/breadcrumbs';
import type { BreadcrumbItem, RenderBreadcrumbLink } from '../ui/breadcrumbs/breadcrumbs.types';

const renderLink: RenderBreadcrumbLink = (item, { className, children }) => (
  <a href={item.href} className={className} onClick={onLinkClick}>
    {children}
  </a>
);

export function LineageTrail({ items }: { items: readonly BreadcrumbItem[] }) {
  return <Breadcrumbs items={items} renderLink={renderLink} />;
}
