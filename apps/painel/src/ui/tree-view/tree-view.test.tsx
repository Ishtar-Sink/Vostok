import { cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { TreeView } from './tree-view';
import type { RenderTreeLink, TreeNode } from './tree-view.types';

afterEach(cleanup);

const nodes: readonly TreeNode[] = [
  {
    id: 'specs',
    label: 'Specs',
    children: [
      { id: 'spec-1', label: 'SPEC-001', children: [{ id: 'task-1', label: 'TASK-01' }] },
      { id: 'spec-2', label: 'SPEC-002' },
    ],
  },
  { id: 'docs', label: 'Docs', href: '#docs', badge: '3' },
  { id: 'memoria', label: 'Memória', meta: 'nova' },
];

interface HarnessProps {
  initial?: string[];
  selected?: string;
  onSelect?: (id: string) => void;
  onExpandedChange?: (ids: string[]) => void;
  renderLink?: RenderTreeLink;
}

function Harness({ initial = [], selected, onSelect, onExpandedChange, renderLink }: HarnessProps) {
  const [expanded, setExpanded] = useState<string[]>(initial);
  return (
    <TreeView
      label="Arquivos"
      nodes={nodes}
      expanded={expanded}
      selected={selected}
      onSelect={onSelect}
      renderLink={renderLink}
      onExpandedChange={(ids) => {
        onExpandedChange?.(ids);
        setExpanded(ids);
      }}
    />
  );
}

function item(id: string): HTMLElement {
  const found = screen.getAllByRole('treeitem').find((el) => el.dataset.nodeId === id);
  if (!found) throw new Error(`Nó ${id} não está visível.`);
  return found;
}

describe('TreeView', () => {
  it('role tree com o nome de label e treeitem por nó', () => {
    render(<Harness />);
    expect(screen.getByRole('tree', { name: 'Arquivos' })).toBeTruthy();
    expect(screen.getAllByRole('treeitem')).toHaveLength(3);
  });

  it('nó com filhos leva aria-expanded e aria-level', () => {
    render(<Harness initial={['specs']} />);
    expect(item('specs').getAttribute('aria-expanded')).toBe('true');
    expect(item('specs').getAttribute('aria-level')).toBe('1');
    expect(item('spec-1').getAttribute('aria-level')).toBe('2');
    expect(item('spec-1').getAttribute('aria-expanded')).toBe('false');
    expect(item('memoria').hasAttribute('aria-expanded')).toBe(false);
  });

  it('ArrowRight abre o nó fechado chamando onExpandedChange com o id', async () => {
    const user = userEvent.setup();
    const onExpandedChange = vi.fn();
    render(<Harness onExpandedChange={onExpandedChange} />);
    item('specs').focus();
    await user.keyboard('{ArrowRight}');
    expect(onExpandedChange).toHaveBeenCalledWith(['specs']);
    expect(item('specs').getAttribute('aria-expanded')).toBe('true');
  });

  it('ArrowRight num nó aberto foca o primeiro filho', async () => {
    const user = userEvent.setup();
    render(<Harness initial={['specs']} />);
    item('specs').focus();
    await user.keyboard('{ArrowRight}');
    expect(document.activeElement).toBe(item('spec-1'));
  });

  it('ArrowLeft fecha o nó aberto', async () => {
    const user = userEvent.setup();
    const onExpandedChange = vi.fn();
    render(<Harness initial={['specs']} onExpandedChange={onExpandedChange} />);
    item('specs').focus();
    await user.keyboard('{ArrowLeft}');
    expect(onExpandedChange).toHaveBeenCalledWith([]);
    expect(item('specs').getAttribute('aria-expanded')).toBe('false');
  });

  it('ArrowLeft num nó fechado foca o pai', async () => {
    const user = userEvent.setup();
    render(<Harness initial={['specs']} />);
    item('spec-2').focus();
    await user.keyboard('{ArrowLeft}');
    expect(document.activeElement).toBe(item('specs'));
  });

  it('ArrowDown e ArrowUp movem o foco entre nós visíveis', async () => {
    const user = userEvent.setup();
    render(<Harness initial={['specs']} />);
    item('specs').focus();
    await user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(item('spec-1'));
    await user.keyboard('{ArrowDown}');
    expect(document.activeElement).toBe(item('spec-2'));
    await user.keyboard('{ArrowUp}');
    expect(document.activeElement).toBe(item('spec-1'));
  });

  it('Home e End vão ao primeiro e ao último nó visível', async () => {
    const user = userEvent.setup();
    render(<Harness initial={['specs']} />);
    item('docs').focus();
    await user.keyboard('{Home}');
    expect(document.activeElement).toBe(item('specs'));
    await user.keyboard('{End}');
    expect(document.activeElement).toBe(item('memoria'));
  });

  it('digitar uma letra foca o próximo nó que começa com ela', async () => {
    const user = userEvent.setup();
    render(<Harness initial={['specs']} />);
    item('specs').focus();
    await user.keyboard('d');
    expect(document.activeElement).toBe(item('docs'));
    await user.keyboard('s');
    expect(document.activeElement).toBe(item('specs'));
  });

  it('Enter chama onSelect com o id', async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(<Harness onSelect={onSelect} />);
    item('memoria').focus();
    await user.keyboard('{Enter}');
    expect(onSelect).toHaveBeenCalledWith('memoria');
  });

  it('o nó selecionado leva aria-selected true', () => {
    render(<Harness selected="memoria" />);
    expect(item('memoria').getAttribute('aria-selected')).toBe('true');
    expect(item('docs').getAttribute('aria-selected')).toBe('false');
  });

  it('só um nó tem tabindex 0', () => {
    render(<Harness initial={['specs']} selected="spec-2" />);
    const focaveis = screen.getAllByRole('treeitem').filter((el) => el.tabIndex === 0);
    expect(focaveis).toEqual([item('spec-2')]);
  });

  it('clicar na seta alterna a expansão sem selecionar', async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(<Harness onSelect={onSelect} />);
    const seta = item('specs').querySelector('[data-open]') as HTMLElement;
    await user.click(seta);
    expect(item('specs').getAttribute('aria-expanded')).toBe('true');
    expect(onSelect).not.toHaveBeenCalled();
  });

  it('nó com href é link e renderLink o desenha', () => {
    const renderLink: RenderTreeLink = (node, props) => (
      <a href={`/rota/${node.id}`} data-custom="sim" className={props.className}>
        {props.children}
      </a>
    );
    const { unmount } = render(<Harness />);
    expect(screen.getByRole('link', { name: 'Docs' }).getAttribute('href')).toBe('#docs');
    unmount();
    render(<Harness renderLink={renderLink} selected="docs" />);
    const link = screen.getByRole('link', { name: 'Docs' });
    expect(link.getAttribute('href')).toBe('/rota/docs');
    expect(link.getAttribute('data-custom')).toBe('sim');
  });

  it('filhos de nó recolhido não são renderizados', () => {
    render(<Harness />);
    expect(screen.queryAllByRole('treeitem').find((el) => el.dataset.nodeId === 'spec-1')).toBeUndefined();
    expect(screen.queryByRole('group')).toBeNull();
  });

  it('sem violação de axe', async () => {
    const { container } = render(<Harness initial={['specs', 'spec-1']} selected="task-1" />);
    const resultado = await axe.run(container, { rules: { 'color-contrast': { enabled: false } } });
    expect(resultado.violations).toEqual([]);
  });
});
