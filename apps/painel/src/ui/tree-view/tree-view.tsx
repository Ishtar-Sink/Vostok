import { useRef, useState } from 'react';
import type { FocusEvent, KeyboardEvent, ReactNode } from 'react';
import styles from './tree-view.module.css';
import type { RenderTreeLink, TreeNode, TreeViewProps } from './tree-view.types';

interface VisibleNode {
  node: TreeNode;
  parentId: string | undefined;
}

function hasChildren(node: TreeNode): boolean {
  return (node.children?.length ?? 0) > 0;
}

function collectVisible(
  nodes: readonly TreeNode[],
  expanded: ReadonlySet<string>,
  parentId: string | undefined,
  into: VisibleNode[],
): VisibleNode[] {
  for (const node of nodes) {
    into.push({ node, parentId });
    if (hasChildren(node) && expanded.has(node.id)) {
      collectVisible(node.children ?? [], expanded, node.id, into);
    }
  }
  return into;
}

interface RowContext {
  expanded: ReadonlySet<string>;
  selected: string | undefined;
  focusedId: string | undefined;
  renderLink: RenderTreeLink | undefined;
  toggle: (id: string) => void;
  choose: (id: string) => void;
}

function NodeLabel({ node, context }: { node: TreeNode; context: RowContext }) {
  if (node.href === undefined) return <span className={styles.label}>{node.label}</span>;
  const current = context.selected === node.id ? ('page' as const) : undefined;
  if (context.renderLink) {
    return context.renderLink(node, {
      className: styles.label ?? '',
      'aria-current': current,
      children: node.label,
    });
  }
  return (
    <a href={node.href} className={styles.label} aria-current={current} tabIndex={-1}>
      {node.label}
    </a>
  );
}

function TreeItem({ node, level, context }: { node: TreeNode; level: number; context: RowContext }) {
  const branch = hasChildren(node);
  const open = branch && context.expanded.has(node.id);
  const twist: ReactNode = branch ? (
    // A seta é só um atalho do mouse; o teclado abre e fecha pelas setas da árvore.
    // eslint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-static-element-interactions
    <span
      className={styles.twist}
      aria-hidden="true"
      data-open={open}
      onClick={(event) => {
        event.stopPropagation();
        context.toggle(node.id);
      }}
    >
      ›
    </span>
  ) : (
    <span className={styles.twist} aria-hidden="true" />
  );
  return (
    <li
      role="treeitem"
      aria-level={level}
      aria-expanded={branch ? open : undefined}
      aria-selected={context.selected === node.id}
      tabIndex={context.focusedId === node.id ? 0 : -1}
      data-node-id={node.id}
      className={styles.item}
    >
      {/* O clique na linha só escolhe o nó; o foco e as teclas ficam no treeitem. */}
      {/* eslint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-static-element-interactions */}
      <div
        className={styles.row}
        onClick={() => {
          context.choose(node.id);
        }}
      >
        {twist}
        {node.icon === undefined ? null : (
          <span className={styles.icon} aria-hidden="true">
            {node.icon}
          </span>
        )}
        <NodeLabel node={node} context={context} />
        {node.badge === undefined ? null : <span className={styles.badge}>{node.badge}</span>}
        {node.meta === undefined ? null : <span className={styles.meta}>{node.meta}</span>}
      </div>
      {open ? (
        <ul role="group" className={styles.group}>
          {(node.children ?? []).map((child) => (
            <TreeItem key={child.id} node={child} level={level + 1} context={context} />
          ))}
        </ul>
      ) : null}
    </li>
  );
}

function findByInitial(visible: readonly VisibleNode[], from: number, letter: string): number {
  for (let step = 1; step <= visible.length; step += 1) {
    const index = (from + step) % visible.length;
    const label = visible[index]?.node.label ?? '';
    if (label.charAt(0).toLowerCase() === letter.toLowerCase()) return index;
  }
  return -1;
}

/** Árvore com o padrão `tree` da ARIA: setas abrem, fecham e movem; a letra busca o próximo nó. */
export function TreeView({
  label,
  nodes,
  expanded,
  onExpandedChange,
  selected,
  onSelect,
  renderLink,
}: TreeViewProps) {
  const root = useRef<HTMLUListElement>(null);
  const open = new Set(expanded);
  const visible = collectVisible(nodes, open, undefined, []);
  const [focusedState, setFocusedState] = useState<string | undefined>(selected);
  const focusedId = visible.some((entry) => entry.node.id === focusedState)
    ? focusedState
    : (visible.find((entry) => entry.node.id === selected) ?? visible[0])?.node.id;

  function focusNode(id: string | undefined) {
    if (id === undefined) return;
    setFocusedState(id);
    const items = root.current?.querySelectorAll<HTMLElement>('[data-node-id]') ?? [];
    Array.from(items)
      .find((item) => item.dataset.nodeId === id)
      ?.focus();
  }

  function toggle(id: string) {
    onExpandedChange(open.has(id) ? expanded.filter((value) => value !== id) : [...expanded, id]);
  }

  function choose(id: string) {
    focusNode(id);
    onSelect?.(id);
  }

  function handleArrowRight(entry: VisibleNode, index: number) {
    if (!hasChildren(entry.node)) return;
    if (!open.has(entry.node.id)) toggle(entry.node.id);
    else focusNode(visible[index + 1]?.node.id);
  }

  function handleArrowLeft(entry: VisibleNode) {
    if (hasChildren(entry.node) && open.has(entry.node.id)) toggle(entry.node.id);
    else focusNode(entry.parentId);
  }

  function handleFocus(event: FocusEvent<HTMLUListElement>) {
    const id = (event.target as HTMLElement).dataset.nodeId;
    if (id !== undefined) setFocusedState(id);
  }

  function handleKeyDown(event: KeyboardEvent<HTMLUListElement>) {
    const index = visible.findIndex((entry) => entry.node.id === focusedId);
    const entry = visible[index];
    if (!entry || event.altKey || event.ctrlKey || event.metaKey) return;
    const handlers: Record<string, () => void> = {
      ArrowRight: () => { handleArrowRight(entry, index); },
      ArrowLeft: () => { handleArrowLeft(entry); },
      ArrowDown: () => { focusNode(visible[Math.min(index + 1, visible.length - 1)]?.node.id); },
      ArrowUp: () => { focusNode(visible[Math.max(index - 1, 0)]?.node.id); },
      Home: () => { focusNode(visible[0]?.node.id); },
      End: () => { focusNode(visible[visible.length - 1]?.node.id); },
      Enter: () => { onSelect?.(entry.node.id); },
    };
    const handler = handlers[event.key];
    if (handler) {
      event.preventDefault();
      handler();
      return;
    }
    if (event.key.length !== 1 || event.key === ' ') return;
    const found = findByInitial(visible, index, event.key);
    if (found >= 0) focusNode(visible[found]?.node.id);
  }

  const context: RowContext = { expanded: open, selected, focusedId, renderLink, toggle, choose };
  return (
    // O onKeyDown da árvore trata a navegação dos treeitems, que são os elementos focáveis.
    // eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <ul ref={root} role="tree" aria-label={label} className={styles.tree} onKeyDown={handleKeyDown} onFocus={handleFocus}>
      {nodes.map((node) => (
        <TreeItem key={node.id} node={node} level={1} context={context} />
      ))}
    </ul>
  );
}
