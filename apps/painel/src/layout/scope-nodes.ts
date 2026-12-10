import type { OpenSpec, ProjectSummary } from '../shared/api';
import type { TreeNode } from '../ui/tree-view/tree-view.types';

function taskNode(spec: string, task: { id: string }): TreeNode {
  return { id: `${spec}/${task.id}`, label: task.id, href: `/tarefas/${spec}/${task.id}` };
}

function specNode(spec: OpenSpec): TreeNode {
  const id = spec.meta.id;
  const done = spec.tasks.filter((task) => task.status === 'done').length;
  const node: TreeNode = { id, label: id, href: `/specs/${id}`, meta: `${String(done)}/${String(spec.tasks.length)}` };
  if (spec.tasks.length === 0) return node;
  return { ...node, children: spec.tasks.map((task) => taskNode(id, task)) };
}

function projectNode(project: ProjectSummary, specs: readonly OpenSpec[]): TreeNode {
  const node: TreeNode = {
    id: project.id,
    label: project.id,
    href: `/projetos/${project.id}`,
    meta: `${String(project.tasks_done)}/${String(project.tasks_total)}`,
  };
  const children = specs.filter((spec) => spec.meta.parent === project.id).map(specNode);
  return children.length > 0 ? { ...node, children } : node;
}

/** Nós do escopo: projetos abertos com as specs filhas e, depois, as specs sem projeto aberto. */
export function scopeNodes(projects: readonly ProjectSummary[], specs: readonly OpenSpec[]): TreeNode[] {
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
