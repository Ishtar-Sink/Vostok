import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { CatalogSetting } from '../../../shared/api';
import { CompositeInput } from './composite-input';

afterEach(cleanup);

const SHAPES: Record<string, string> = {
  profile_weights: [
    'files_create: 2       # arquivos a criar',
    'files_change: 1       # arquivos a alterar',
    'ids_covered: 1        # IDs da spec cobertos (coluna "Cobre" do plano)',
    'public_contract: 4    # muda um contrato ou interface pública',
    'inference: 4          # depende de inferência',
    'high_risk: 4          # cobre um risco de impacto alto',
  ].join('\n'),
  profile_judgment: '- [high_risk, public_contract]\n- [high_risk, inference]',
  load_personas: 'ui-ux-designer:\n  quando: ["*.html", "*.css", "*.scss", "*.tsx", "*.jsx", "*.vue", "*.svelte"]\n  etapas: [approve-plan, execute-task]',
  'models.profiles': 'mecanica:\n  fallback:\n    claude-code: haiku\npadrao:\n  fallback:\n    claude-code: sonnet\njulgamento:\n  fallback:\n    claude-code: opus',
  'context.skills': 'adjust-plan:\n  - rules/agent/writing.md\n  - context/glossario.md\n  - config/tasks.yml\nadjust-spec:\n  - rules/agent/writing.md\n  - rules/project/naming-convention.md',
  'documents.light': 'bg: "#f3f0fa"\nprimary: "#6d28d9"\naccent: "#0e7490"\nshadow_sm: "0 1px 2px rgba(42, 24, 96, 0.08)"',
};

const setting = (chave: string): CatalogSetting => ({
  chave,
  arquivo: `${chave.split('.')[0]}.yml`,
  tipo: 'yaml',
  rotulo: chave,
  ajuda: '',
  categoria: 'Teste', nivel: 'essencial', subgrupo: null,
  estrutural: false,
  valor: '',
});

function Harness({ chave, start, onChange }: { chave: string; start: string; onChange: (texto: string) => void }) {
  const [value, setValue] = useState(start);
  return <CompositeInput setting={setting(chave)} value={value} onChange={(next) => { onChange(next); setValue(next); }} />;
}

function show(chave: string, start: string) {
  const onChange = vi.fn();
  render(<Harness chave={chave} start={start} onChange={onChange} />);
  const last = () => onChange.mock.calls.at(-1)![0] as string;
  return { onChange, last };
}

describe('CompositeInput', () => {
  it('mapa de números vira um campo de número por chave', () => {
    const { last } = show('tasks.profile_weights', SHAPES.profile_weights!);
    expect(screen.getAllByRole('spinbutton')).toHaveLength(6);
    expect((screen.getByRole('spinbutton', { name: 'files_create' }) as HTMLInputElement).value).toBe('2');
    fireEvent.click(screen.getByRole('button', { name: 'Aumentar files_create' }));
    expect(last()).toContain('files_create: 3       # arquivos a criar');
    expect(last().split('\n')).toHaveLength(6);
  });

  it('cor do tema tem seletor e token que não é cor fica como texto', () => {
    const { last } = show('documents.light', SHAPES['documents.light']!);
    expect(screen.getByLabelText('Seletor de cor: primary')).toBeTruthy();
    expect(screen.queryByLabelText('Seletor de cor: shadow_sm')).toBeNull();
    expect(screen.getByRole('textbox', { name: 'shadow_sm' })).toBeTruthy();
    fireEvent.input(screen.getByLabelText('Seletor de cor: primary'), { target: { value: '#0e7490' } });
    expect(last()).toContain('primary: "#0e7490"');
  });

  it('a cor segue campo de cor enquanto se digita um valor incompleto', () => {
    const { last } = show('documents.light', SHAPES['documents.light']!);
    const field = () => screen.getByRole('textbox', { name: 'primary' });
    fireEvent.input(field(), { target: { value: '' } });
    expect(screen.getByLabelText('Seletor de cor: primary')).toBeTruthy();
    fireEvent.input(field(), { target: { value: '#0e7' } });
    expect(within(document.querySelector('[data-campo="primary"]')!).getByText('Use o formato #rrggbb.')).toBeTruthy();
    expect(last()).toContain('primary: "#0e7"');
  });

  it('revisores viram um bloco de campos por item com incluir e remover', () => {
    const { last } = show('reviews.load_personas', SHAPES.load_personas!);
    const group = screen.getByRole('group', { name: 'ui-ux-designer' });
    expect(within(group).getByRole('textbox', { name: 'quando' })).toBeTruthy();
    expect(within(group).getByRole('textbox', { name: 'etapas' })).toBeTruthy();
    fireEvent.input(screen.getByRole('textbox', { name: 'Nome do novo item' }), { target: { value: 'revisor-novo' } });
    fireEvent.click(screen.getByRole('button', { name: 'Incluir' }));
    const added = screen.getByRole('group', { name: 'revisor-novo' });
    expect(within(added).getByRole('textbox', { name: 'quando' })).toBeTruthy();
    expect(last()).toContain('revisor-novo:');
    fireEvent.click(screen.getByRole('button', { name: 'Remover revisor-novo' }));
    expect(screen.queryByRole('group', { name: 'revisor-novo' })).toBeNull();
    expect(last()).toBe(SHAPES.load_personas);
  });

  it('lista vazia de revisores inclui item pelo modelo da chave', () => {
    const { last } = show('reviews.diff_reviewers', '');
    fireEvent.input(screen.getByRole('textbox', { name: 'Nome do novo item' }), { target: { value: 'rev-ui' } });
    fireEvent.click(screen.getByRole('button', { name: 'Incluir' }));
    const group = screen.getByRole('group', { name: 'rev-ui' });
    expect(within(group).getByRole('textbox', { name: 'quando' })).toBeTruthy();
    expect(within(group).getByRole('textbox', { name: 'momento' })).toBeTruthy();
    expect(within(group).getByRole('switch', { name: 'bloqueia' })).toBeTruthy();
    expect(last()).toBe('rev-ui:\n  quando: []\n  momento: after_check\n  bloqueia: false');
    fireEvent.click(within(group).getByRole('switch'));
    expect(last()).toContain('bloqueia: true');
  });

  it('nome de item vazio ou repetido é recusado', () => {
    const { onChange } = show('reviews.load_personas', SHAPES.load_personas!);
    fireEvent.click(screen.getByRole('button', { name: 'Incluir' }));
    expect(screen.getByRole('alert').textContent).toBe('Informe um nome.');
    fireEvent.input(screen.getByRole('textbox', { name: 'Nome do novo item' }), { target: { value: 'ui-ux-designer' } });
    fireEvent.click(screen.getByRole('button', { name: 'Incluir' }));
    expect(screen.getByRole('alert').textContent).toBe('Já existe um item com este nome.');
    expect(onChange).not.toHaveBeenCalled();
  });

  it('combinações viram uma lista por item', () => {
    const { last } = show('tasks.profile_judgment', SHAPES.profile_judgment!);
    expect(screen.getByRole('textbox', { name: 'Combinação 1' })).toBeTruthy();
    expect(screen.getByRole('textbox', { name: 'Combinação 2' })).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Remover combinação 2' }));
    expect(last()).toBe('- [high_risk, public_contract]');
    fireEvent.click(screen.getByRole('button', { name: 'Incluir combinação' }));
    expect(last()).toBe('- [high_risk, public_contract]\n- []');
  });

  it('mapa em três níveis abre em grupos', () => {
    show('models.profiles', SHAPES['models.profiles']!);
    const group = screen.getByRole('group', { name: 'mecanica' });
    expect(within(group).getByRole('group', { name: 'fallback' })).toBeTruthy();
    expect((within(group).getByRole('textbox', { name: 'claude-code' }) as HTMLInputElement).value).toBe('haiku');
  });

  it('mapa de listas vira um item por chave', () => {
    const { last } = show('context.skills', SHAPES['context.skills']!);
    expect(screen.getByRole('group', { name: 'adjust-plan' })).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Remover adjust-plan' }));
    expect(last()).toBe('adjust-spec:\n  - rules/agent/writing.md\n  - rules/project/naming-convention.md');
  });

  it('valor fora do formato conhecido cai no texto YAML', () => {
    const { last } = show('reviews.diff_reviewers', '- a: 1');
    expect((screen.getByRole('textbox', { name: 'reviews.diff_reviewers' }) as HTMLTextAreaElement).value).toBe('- a: 1');
    expect(screen.getByText('Formato não reconhecido: edite o texto YAML.')).toBeTruthy();
    fireEvent.input(screen.getByRole('textbox', { name: 'reviews.diff_reviewers' }), { target: { value: '- a: 2' } });
    expect(last()).toBe('- a: 2');
  });

  it('mapa vazio sem modelo mostra o texto', () => {
    show('tasks.extra', '');
    expect(screen.getByRole('textbox', { name: 'tasks.extra' }).tagName).toBe('TEXTAREA');
  });
});
