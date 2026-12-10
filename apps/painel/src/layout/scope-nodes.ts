import type { OpenSpec, ProjectSummary, TaskSummary } from '../shared/api';
import { taskLevel, type LevelId } from '../shared/work-item/level-chip';
import type { TreeNode } from '../ui/tree-view/tree-view.types';

export interface ScopeNode extends TreeNode {
  level: LevelId;
  itemId: string;
  title: string;
  done: number;
  total: number;
  blocked: boolean;
  children?: readonly ScopeNode[];
}

function taskNode(spec: string, task: TaskSummary): ScopeNode {
  const done = task.status === 'done';
  return {
    id: `${spec}/${task.id}`,
    label: task.id,
    href: `/tarefas/${spec}/${task.id}`,
    level: taskLevel(task.type),
    itemId: task.id,
    title: task.title,
    done: done ? 1 : 0,
    total: 1,
    blocked: task.status === 'blocked',
  };
}

function specNode(spec: OpenSpec): ScopeNode {
  const id = spec.meta.id;
  const node: ScopeNode = {
    id,
    label: id,
    href: `/specs/${id}`,
    level: 'spec',
    itemId: id,
    title: spec.meta.title,
    done: spec.tasks.filter((task) => task.status === 'done').length,
    total: spec.tasks.length,
    blocked: false,
  };
  if (spec.tasks.length === 0) return node;
  return { ...node, children: spec.tasks.map((task) => taskNode(id, task)) };
}

function projectNode(project: ProjectSummary, specs: readonly OpenSpec[]): ScopeNode {
  const node: ScopeNode = {
    id: project.id,
    label: project.id,
    href: `/projetos/${project.id}`,
    level: 'project',
    itemId: project.id,
    title: project.title,
    done: project.tasks_done,
    total: project.tasks_total,
    blocked: false,
  };
  const children = specs.filter((spec) => spec.meta.parent === project.id).map(specNode);
  return children.length > 0 ? { ...node, children } : node;
}

/** Nós do escopo: projetos abertos com as specs filhas e, depois, as specs sem projeto aberto. */
export function scopeNodes(projects: readonly ProjectSummary[], specs: readonly OpenSpec[]): ScopeNode[] {
  const open = projects.filter((project) => !project.archived);
  const openIds = new Set(open.map((project) => project.id));
  const loose = specs.filter((spec) => !spec.meta.parent || !openIds.has(spec.meta.parent));
  return [...open.map((project) => projectNode(project, specs)), ...loose.map(specNode)];
}

function pathTo(id: string, nodes: readonly TreeNode[], trail: readonly string[]): string[] | null {
  for (const node of nodes) {
    if (node.id === id) return [...trail];
    const found = pathTo(id, node.children ?? [], [...trail, node.id]);
    if (found) return found;
  }
  return null;
}

/** Ids dos pais do nó, do mais alto ao mais baixo; vazio se o nó não existe. */
export function ancestorIds(id: string | undefined, nodes: readonly TreeNode[]): string[] {
  return id ? (pathTo(id, nodes, []) ?? []) : [];
}

/** Endereço do nó, ou `undefined` se ele não existe ou não tem endereço. */
export function nodeHref(id: string, nodes: readonly TreeNode[]): string | undefined {
  for (const node of nodes) {
    if (node.id === id) return node.href;
    const found = nodeHref(id, node.children ?? []);
    if (found) return found;
  }
  return undefined;
}

export interface ScopeBranch {
  nodes: ScopeNode[];
  expanded: string[];
  hidden: number;
  parent?: ScopeNode;
}

function withoutChildren(node: ScopeNode): ScopeNode {
  return { ...node, children: undefined };
}

function findNode(id: string, nodes: readonly ScopeNode[]): ScopeNode | undefined {
  for (const node of nodes) {
    if (node.id === id) return node;
    const found = findNode(id, node.children ?? []);
    if (found) return found;
  }
  return undefined;
}

function chain(parents: readonly ScopeNode[], leaf: ScopeNode): ScopeNode {
  return parents.reduceRight<ScopeNode>((child, parent) => ({ ...parent, children: [child] }), leaf);
}

/** Ramo do escopo: as raízes sem seleção; com ela, só a cadeia de pais, o nó e os filhos dele. */
export function scopeBranch(nodes: readonly ScopeNode[], selected: string | undefined): ScopeBranch {
  const target = selected ? findNode(selected, nodes) : undefined;
  if (!selected || !target) return { nodes: nodes.map(withoutChildren), expanded: [], hidden: 0 };
  const parentIds = ancestorIds(selected, nodes);
  const parents = parentIds.map((id) => findNode(id, nodes) as ScopeNode);
  const leaf: ScopeNode = { ...target, children: target.children?.map(withoutChildren) };
  const parent = parents[parents.length - 1];
  return {
    nodes: [chain(parents, leaf)],
    expanded: parentIds,
    hidden: parent ? (parent.children?.length ?? 1) - 1 : 0,
    parent,
  };
}
