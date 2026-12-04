import { useId, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import type { CatalogSetting } from '../../../shared/api';
import { Button } from '../../../ui/button/button';
import { NumberField } from '../../../ui/number-field/number-field';
import { Switch } from '../../../ui/switch/switch';
import { TagField } from '../../../ui/tag-field/tag-field';
import { BlockInput } from './block-input';
import { COLOR_PATTERN, ColorInput } from './color-input';
import styles from './fields.module.css';
import { TextInput } from './text-input';
import { emptyLike, parseYaml, stringifyYaml, type YamlList, type YamlMap, type YamlNode, type YamlScalar } from './yaml-shape';

/** Modelo do item novo de um mapa de itens, quando o primeiro item não serve de molde. */
export const ITEM_TEMPLATES: Record<string, string> = {
  'reviews.diff_reviewers': 'quando: []\nmomento: after_check\nbloqueia: false',
  'reviews.load_personas': 'quando: []\netapas: [approve-plan, execute-task]',
};

const ITEM_NAME = /^[A-Za-z0-9_][\w.-]*$/;
const NOTICE = 'Formato não reconhecido: edite o texto YAML.';

type Path = Array<string | number>;

interface Ctx {
  root: YamlNode;
  emit: (root: YamlNode) => void;
  colors: Set<string>;
}

function replaceAt(node: YamlNode, path: Path, fn: (found: YamlNode) => YamlNode): YamlNode {
  const [head, ...rest] = path;
  if (head === undefined) return fn(node);
  if (node.kind === 'mapa') {
    return { ...node, entries: node.entries.map((entry) => (entry.key === head ? { key: entry.key, node: replaceAt(entry.node, rest, fn) } : entry)) };
  }
  return node;
}

const update = (ctx: Ctx, path: Path, fn: (found: YamlNode) => YamlNode) => ctx.emit(replaceAt(ctx.root, path, fn));
const campo = (path: Path) => path.join('.');
const emptyList = (): YamlList => ({ kind: 'lista', items: [], flow: true, trailing: '' });

function itemModel(chave: string, map: YamlMap): YamlNode | null {
  const template = ITEM_TEMPLATES[chave];
  if (template) return parseYaml(template);
  return map.entries[0] ? emptyLike(map.entries[0].node) : null;
}

function isItems(map: YamlMap, chave: string): boolean {
  if (map.entries.length === 0) return chave in ITEM_TEMPLATES;
  return map.entries.every((entry) => entry.node.kind === 'mapa') || map.entries.every((entry) => entry.node.kind === 'lista');
}

function Scalar({ node, path, label, ctx }: { node: YamlScalar; path: Path; label: string; ctx: Ctx }) {
  const change = (value: YamlScalar['value'], quote: YamlScalar['quote'] = node.quote) => update(ctx, path, () => ({ ...node, value, quote }));
  const key = campo(path);
  let field: ReactNode;
  if (typeof node.value === 'number') {
    field = <NumberField label={label} value={node.value} step={1} min={0} onChange={(next) => change(next ?? 0)} />;
  } else if (typeof node.value === 'boolean') {
    field = <Switch label={label} checked={node.value} onChange={(next) => change(next)} />;
  } else {
    if (COLOR_PATTERN.test(node.value)) ctx.colors.add(key);
    field = ctx.colors.has(key)
      ? <ColorInput label={label} value={node.value} onChange={(next) => change(next, '"')} />
      : <TextInput label={label} value={node.value} onChange={(next) => change(next)} />;
  }
  return <div data-campo={key}>{field}</div>;
}

function Combinations({ node, path, ctx }: { node: Extract<YamlNode, { kind: 'listas' }>; path: Path; ctx: Ctx }) {
  const set = (items: YamlList[]) => update(ctx, path, () => ({ kind: 'listas', items }));
  return (
    <div className={styles.stack} data-campo={campo(path)}>
      {node.items.map((item, index) => (
        <div key={index} className={styles.combo}>
          <TagField
            label={`Combinação ${index + 1}`}
            values={item.items}
            onChange={(values) => set(node.items.map((other, at) => (at === index ? { ...other, items: values } : other)))}
          />
          <Button size="small" variant="ghost" aria-label={`Remover combinação ${index + 1}`} onClick={() => set(node.items.filter((_, at) => at !== index))}>
            Remover
          </Button>
        </div>
      ))}
      <div>
        <Button size="small" onClick={() => set([...node.items, emptyList()])}>Incluir combinação</Button>
      </div>
    </div>
  );
}

function Node({ node, path, label, ctx }: { node: YamlNode; path: Path; label: string; ctx: Ctx }) {
  switch (node.kind) {
    case 'escalar':
      return <Scalar node={node} path={path} label={label} ctx={ctx} />;
    case 'lista':
      return (
        <div data-campo={campo(path)}>
          <TagField label={label} values={node.items} onChange={(items) => update(ctx, path, () => ({ ...node, items }))} />
        </div>
      );
    case 'listas':
      return <Combinations node={node} path={path} ctx={ctx} />;
    case 'mapa':
      return (
        <fieldset className={`${styles.group} ${styles.nested}`} data-campo={campo(path)}>
          <legend>{label}</legend>
          <Entries node={node} path={path} ctx={ctx} />
        </fieldset>
      );
  }
}

function Entries({ node, path, ctx }: { node: YamlMap; path: Path; ctx: Ctx }) {
  return (
    <div className={styles.entries}>
      {node.entries.map((entry) => (
        <Node key={entry.key} node={entry.node} path={[...path, entry.key]} label={entry.key} ctx={ctx} />
      ))}
    </div>
  );
}

function ItemAdder({ names, onAdd }: { names: string[]; onAdd: (name: string) => void }) {
  const id = useId();
  const [name, setName] = useState('');
  const [error, setError] = useState('');

  function add() {
    const clean = name.trim();
    if (clean === '') return setError('Informe um nome.');
    if (names.includes(clean)) return setError('Já existe um item com este nome.');
    if (!ITEM_NAME.test(clean)) return setError('Use letras, números, ponto, hífen e sublinhado.');
    setError('');
    setName('');
    onAdd(clean);
  }

  return (
    <div className={styles.add}>
      <div className={styles.field}>
        <label htmlFor={id} className={styles.label}>Nome do novo item</label>
        <input
          id={id}
          type="text"
          name="novo-item"
          className={[styles.control, styles.mono].join(' ')}
          value={name}
          spellCheck={false}
          aria-invalid={error ? true : undefined}
          onInput={(event) => {
            setName(event.currentTarget.value);
            setError('');
          }}
          onKeyDown={(event) => {
            if (event.key === 'Enter') {
              event.preventDefault();
              add();
            }
          }}
        />
        {error ? <p role="alert" className={styles.error}>{error}</p> : null}
      </div>
      <Button onClick={add}>Incluir</Button>
    </div>
  );
}

function Items({ node, chave, ctx }: { node: YamlMap; chave: string; ctx: Ctx }) {
  const model = itemModel(chave, node);
  const remove = (key: string) => ctx.emit({ ...node, entries: node.entries.filter((entry) => entry.key !== key) });
  return (
    <div className={styles.stack}>
      {node.entries.map((entry) => (
        <fieldset key={entry.key} className={styles.group} data-campo={entry.key}>
          <legend>{entry.key}</legend>
          <div className={styles.itemHead}>
            <Button size="small" variant="ghost" aria-label={`Remover ${entry.key}`} onClick={() => remove(entry.key)}>Remover</Button>
          </div>
          {entry.node.kind === 'mapa' ? (
            <Entries node={entry.node} path={[entry.key]} ctx={ctx} />
          ) : entry.node.kind === 'lista' ? (
            <TagField
              label={entry.key}
              values={entry.node.items}
              onChange={(items) => update(ctx, [entry.key], (found) => (found.kind === 'lista' ? { ...found, items } : found))}
            />
          ) : (
            <Node node={entry.node} path={[entry.key]} label={entry.key} ctx={ctx} />
          )}
        </fieldset>
      ))}
      {model ? (
        <ItemAdder
          names={node.entries.map((entry) => entry.key)}
          onAdd={(name) => ctx.emit({ ...node, entries: [...node.entries, { key: name, node: model }] })}
        />
      ) : null}
    </div>
  );
}

/** Valor composto (`yaml`) campo a campo; fora das formas conhecidas, cai no texto YAML. */
export function CompositeInput({ setting, value, onChange }: {
  setting: CatalogSetting;
  value: string;
  onChange: (valor: string) => void;
}) {
  const colors = useRef(new Set<string>());
  const labelId = useId();
  const root = parseYaml(value);
  if (!root) return <BlockInput label={setting.rotulo} value={value} notice={NOTICE} onChange={onChange} />;
  if (root.kind === 'mapa' && root.entries.length === 0 && !(setting.chave in ITEM_TEMPLATES)) {
    return <BlockInput label={setting.rotulo} value={value} onChange={onChange} />;
  }
  const ctx: Ctx = { root, emit: (next) => onChange(stringifyYaml(next)), colors: colors.current };
  return (
    <div role="group" aria-labelledby={labelId} className={styles.stack}>
      <span id={labelId} className={styles.label}>{setting.rotulo}</span>
      {root.kind === 'mapa' ? (
        isItems(root, setting.chave) ? <Items node={root} chave={setting.chave} ctx={ctx} /> : <Entries node={root} path={[]} ctx={ctx} />
      ) : (
        <Node node={root} path={[]} label={setting.rotulo} ctx={ctx} />
      )}
    </div>
  );
}
