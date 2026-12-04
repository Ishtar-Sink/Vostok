import { describe, expect, it } from 'vitest';
import { emptyLike, parseYaml, stringifyYaml, type YamlMap } from './yaml-shape';

/** Textos como a CLI os devolve (sem a indentação da chave), copiados de `packages/harness/config/`. */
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

const mapOf = (text: string) => parseYaml(text) as YamlMap;

describe('yaml-shape', () => {
  it('lê e escreve de volta o mesmo texto das formas do harness', () => {
    for (const [name, text] of Object.entries(SHAPES)) {
      const node = parseYaml(text);
      expect(node, name).not.toBeNull();
      expect(stringifyYaml(node!), name).toBe(text);
    }
  });

  it('muda um valor e mantém o comentário da linha', () => {
    const node = mapOf(SHAPES.profile_weights!);
    const entry = node.entries.find((item) => item.key === 'files_create')!;
    expect(entry.node).toMatchObject({ kind: 'escalar', value: 2 });
    (entry.node as { value: number }).value = 3;
    expect(stringifyYaml(node).split('\n')[0]).toBe('files_create: 3       # arquivos a criar');
  });

  it('mantém as aspas originais e põe aspas quando o texto precisa', () => {
    const node = mapOf("a: 'um'\nb: dois\nc: \"tres\"");
    expect(stringifyYaml(node)).toBe("a: 'um'\nb: dois\nc: \"tres\"");
    (node.entries[1]!.node as { value: string }).value = 'x: y';
    (node.entries[0]!.node as { value: string }).value = "it's";
    expect(stringifyYaml(node)).toBe("a: 'it''s'\nb: \"x: y\"\nc: \"tres\"");
  });

  it('põe aspas no texto que seria lido como número, booleano ou comentário', () => {
    const node = mapOf('a: x\nb: y\nc: z\nd: w');
    const values = ['', '12', 'true', '#abc'];
    node.entries.forEach((entry, index) => ((entry.node as { value: string }).value = values[index]!));
    expect(stringifyYaml(node)).toBe('a: ""\nb: "12"\nc: "true"\nd: "#abc"');
  });

  it('cor é escrita sempre entre aspas duplas', () => {
    const node = mapOf('primary: roxo');
    (node.entries[0]!.node as { value: string }).value = '#aabbcc';
    expect(stringifyYaml(node)).toBe('primary: "#aabbcc"');
  });

  it('texto vazio é um mapa vazio', () => {
    expect(parseYaml('')).toEqual({ kind: 'mapa', entries: [] });
    expect(stringifyYaml({ kind: 'mapa', entries: [] })).toBe('');
  });

  it('recusa o que não sabe escrever de volta', () => {
    expect(parseYaml('# comentário\na: 1')).toBeNull();
    expect(parseYaml('a: 1\n# solto\nb: 2')).toBeNull();
    expect(parseYaml('- a: 1')).toBeNull();
    expect(parseYaml('a: |\n  texto')).toBeNull();
    expect(parseYaml('a: { b: 1 }')).toBeNull();
    expect(parseYaml('a:\n   b: 1')).toBeNull();
    expect(parseYaml('a: 1\n\nb: 2')).toBeNull();
  });

  it('lê as formas e escreve o item novo no modelo', () => {
    const node = mapOf(SHAPES.load_personas!);
    const item = node.entries[0]!.node as YamlMap;
    expect(item.entries[0]!.node).toMatchObject({ kind: 'lista', flow: true });
    expect(emptyLike(item)).toEqual({
      kind: 'mapa',
      entries: [
        { key: 'quando', node: { kind: 'lista', items: [], flow: true, trailing: '' } },
        { key: 'etapas', node: { kind: 'lista', items: [], flow: true, trailing: '' } },
      ],
    });
    expect(stringifyYaml(emptyLike(node))).toBe('ui-ux-designer:\n  quando: []\n  etapas: []');
  });

  it('lê a lista de combinações', () => {
    const node = parseYaml(SHAPES.profile_judgment!);
    expect(node).toMatchObject({ kind: 'listas' });
  });
});
