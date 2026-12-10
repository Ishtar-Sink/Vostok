import { useEffect, useMemo, useState } from 'react';
import type { OpenSpec, ProjectSummary } from '../shared/api';
import { navigate, onLinkClick } from '../shared/router';
import { TreeView } from '../ui/tree-view/tree-view';
import type { RenderTreeLink } from '../ui/tree-view/tree-view.types';
import { ancestorIds, nodeHref, scopeNodes } from './scope-nodes';

const renderLink: RenderTreeLink = (node, { className, 'aria-current': current, children }) => (
  <a href={node.href} className={className} aria-current={current} tabIndex={-1} onClick={onLinkClick}>
    {children}
  </a>
);

interface ScopeTreeProps {
  projects: readonly ProjectSummary[];
  specs: readonly OpenSpec[];
  selected?: string;
}

export function ScopeTree({ projects, specs, selected }: ScopeTreeProps) {
  const nodes = useMemo(() => scopeNodes(projects, specs), [projects, specs]);
  const [expanded, setExpanded] = useState<string[]>(() => ancestorIds(selected, nodes));

  useEffect(() => {
    const parents = ancestorIds(selected, nodes);
    setExpanded((current) => {
      const missing = parents.filter((id) => !current.includes(id));
      return missing.length > 0 ? [...current, ...missing] : current;
    });
  }, [selected, nodes]);

  return (
    <TreeView
      label="Escopo"
      nodes={nodes}
      expanded={expanded}
      onExpandedChange={setExpanded}
      selected={selected}
      onSelect={(id) => {
        const href = nodeHref(id, nodes);
        if (href && href !== window.location.pathname) navigate(href);
      }}
      renderLink={renderLink}
    />
  );
}
