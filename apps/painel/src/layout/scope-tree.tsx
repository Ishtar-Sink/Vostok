import { useEffect, useMemo, useState } from 'react';
import type { OpenSpec, ProjectSummary } from '../shared/api';
import { navigate, onLinkClick } from '../shared/router';
import { SeeAllLink } from '../shared/see-all-link';
import { LevelTag } from '../shared/work-item/level-chip';
import { ProgressRing } from '../shared/work-item/progress-ring';
import { TreeView } from '../ui/tree-view/tree-view';
import type { RenderTreeLink } from '../ui/tree-view/tree-view.types';
import { ACTIVE_LIMIT, activeSpecs } from './active-specs';
import { nodeHref, scopeBranch, scopeNodes, type ScopeNode } from './scope-nodes';
import styles from './sidebar.module.css';

const renderLink: RenderTreeLink = (treeNode, { className, 'aria-current': current }) => {
  const node = treeNode as ScopeNode;
  return (
    <a href={node.href} className={[className, styles.treeLink].join(' ')} aria-current={current} tabIndex={-1} onClick={onLinkClick}>
      <span className={styles.treeLine1}>
        <LevelTag level={node.level} />
        <span className={styles.treeId}>{node.itemId}</span>
        <span className={styles.treeSpacer} />
        <ProgressRing done={node.done} total={node.total} blocked={node.blocked} />
      </span>
      <span className={styles.treeTitle}>{node.title}</span>
    </a>
  );
};

interface ScopeTreeProps {
  projects: readonly ProjectSummary[];
  specs: readonly OpenSpec[];
  selected?: string;
  repo: string;
}

/** Lista "Em andamento": as specs mais urgentes, com o link para o Trabalho quando passam do limite. */
function ActiveList({ specs }: { specs: readonly OpenSpec[] }) {
  const active = useMemo(() => activeSpecs(specs), [specs]);
  return (
    <>
      <div className={styles.treeHead}>
        <span className={styles.treeEyebrow}>Em andamento</span>
      </div>
      {active.length === 0 ? (
        <p className={styles.activeEmpty}>Nenhuma spec em andamento.</p>
      ) : (
        <nav aria-label="Em andamento">
          <ul className={styles.activeList}>
            {active.slice(0, ACTIVE_LIMIT).map((item) => (
              <li key={item.id}>
                <a href={item.href} className={styles.activeLink} onClick={onLinkClick}>
                  <span className={styles.treeLine1}>
                    <span className={styles.treeId}>{item.id}</span>
                    <span className={styles.treeSpacer} />
                    <span className={styles.activePending} data-urgency={item.urgency}>
                      {item.pending}
                    </span>
                  </span>
                  <span className={styles.treeTitle}>{item.title}</span>
                </a>
              </li>
            ))}
          </ul>
          {active.length > ACTIVE_LIMIT ? (
            <div className={styles.activeMore}>
              <SeeAllLink href="/projetos" count={active.length} block />
            </div>
          ) : null}
        </nav>
      )}
    </>
  );
}

export function ScopeTree(props: ScopeTreeProps) {
  const all = useMemo(() => scopeNodes(props.projects, props.specs), [props.projects, props.specs]);
  const found = props.selected !== undefined && nodeHref(props.selected, all) !== undefined;
  return found ? <ScopeBranchTree {...props} /> : <ActiveList specs={props.specs} />;
}

function ScopeBranchTree({ projects, specs, selected }: ScopeTreeProps) {
  const all = useMemo(() => scopeNodes(projects, specs), [projects, specs]);
  const branch = useMemo(() => scopeBranch(all, selected), [all, selected]);
  const [expanded, setExpanded] = useState<string[]>(branch.expanded);

  useEffect(() => {
    setExpanded((current) => {
      const missing = branch.expanded.filter((id) => !current.includes(id));
      return missing.length > 0 ? [...current, ...missing] : current;
    });
  }, [branch]);

  const { hidden, parent } = branch;
  return (
    <>
      <div className={styles.treeHead}>
        <span className={styles.treeEyebrow}>Ramo do escopo</span>
        <a href="/projetos" className={styles.treeAll} onClick={onLinkClick}>
          árvore inteira
        </a>
      </div>
      <div className={styles.treeWrap}>
        <TreeView
        label="Escopo"
        nodes={branch.nodes}
        expanded={expanded}
        onExpandedChange={setExpanded}
        selected={selected}
        onSelect={(id) => {
          const href = nodeHref(id, all);
          if (href && href !== window.location.pathname) navigate(href);
        }}
        renderLink={renderLink}
      />
      </div>
      {hidden > 0 && parent ? (
        <p className={styles.treeMore}>
          {hidden} {hidden === 1 ? 'irmão escondido' : 'irmãos escondidos'} ·{' '}
          <a href={parent.href} onClick={onLinkClick}>
            ver em {parent.itemId}
          </a>
        </p>
      ) : null}
    </>
  );
}
