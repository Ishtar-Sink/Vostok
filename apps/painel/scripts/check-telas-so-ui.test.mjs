// @vitest-environment node
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

const script = resolve(import.meta.dirname, 'check-telas-so-ui.mjs');
let root = '';

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'telas-so-ui-'));
  for (const folder of ['features', 'layout', 'shared', 'ui']) mkdirSync(join(root, folder), { recursive: true });
});

afterEach(() => rmSync(root, { recursive: true, force: true }));

function write(relative, content) {
  const file = join(root, relative);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, content);
}

function run(target = root) {
  try {
    const stdout = execFileSync('node', [script, target], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
    return { status: 0, stdout, stderr: '' };
  } catch (error) {
    return { status: error.status, stdout: String(error.stdout ?? ''), stderr: String(error.stderr ?? '') };
  }
}

describe('check-telas-so-ui', () => {
  it('tela só com componentes de ui passa com total_ocorrencias=0', () => {
    write('features/a/a.tsx', 'export const A = () => <div><Button>ok</Button><TextField label="x" /></div>;\n');
    const result = run();
    expect(result.status).toBe(0);
    expect(result.stdout).toContain('total_ocorrencias=0');
  });

  it('uma tela com botão cru é recusada', () => {
    write('features/a/a.tsx', 'export const A = () => <button type="button">x</button>;\n');
    const result = run();
    expect(result.status).toBe(1);
    expect(result.stdout).toContain('controle cru em');
    expect(result.stdout).toContain('total_ocorrencias=1');
  });

  it('uma tela com seleção, campo e área de texto crus é recusada', () => {
    write('features/a/a.tsx', 'export const A = () => <select></select>;\n');
    write('layout/b.tsx', 'export const B = () => <input />;\n');
    write('shared/c.tsx', 'export const C = () => <textarea></textarea>;\n');
    const result = run();
    expect(result.status).toBe(1);
    expect(result.stdout).toContain('total_ocorrencias=3');
  });

  it('um dialog cru é recusado', () => {
    write('features/a/a.tsx', 'export const A = () => <dialog open>x</dialog>;\n');
    const result = run();
    expect(result.status).toBe(1);
    expect(result.stdout).toContain('controle cru em');
  });

  it('o estilo que repete um componente é recusado', () => {
    write('features/a/a.module.css', ".button { color: red; }\n.pill[aria-pressed='true'] { color: blue; }\n.card:hover { color: green; }\n");
    const result = run();
    expect(result.status).toBe(1);
    expect(result.stdout).toContain('estilo repete componente em');
    expect(result.stdout).toContain('total_ocorrencias=3');
  });

  it('classe de layout com nome parecido é aceita', () => {
    write('features/a/a.module.css', '.cardTitle { margin: 0; }\n.buttons { gap: 4px; }\n.tabIntro { margin: 0; }\n.tasksTab { margin: 0; }\n');
    const result = run();
    expect(result.status).toBe(0);
    expect(result.stdout).toContain('total_ocorrencias=0');
  });

  it('a pasta ui, os testes e os demos ficam de fora', () => {
    write('ui/x/x.tsx', 'export const X = () => <button type="button">x</button>;\n');
    write('features/a/x.test.tsx', 'export const X = () => <button type="button">x</button>;\n');
    write('features/a/demo.tsx', 'export const X = () => <button type="button">x</button>;\n');
    const result = run();
    expect(result.status).toBe(0);
    expect(result.stdout).toContain('total_ocorrencias=0');
  });

  it('o seletor de cor e o fieldset do composite-input são aceitos', () => {
    write('features/settings/fields/color-input.tsx', 'export const C = () => <input type="color" />;\n');
    write('features/settings/fields/composite-input.tsx', 'export const C = () => <fieldset></fieldset>;\n');
    expect(run().status).toBe(0);
    write('features/a/outro.tsx', 'export const O = () => <fieldset></fieldset>;\n');
    expect(run().status).toBe(1);
  });

  it('as exceções da lista são aceitas só no arquivo e na tag listados', () => {
    write('features/settings/folder-picker.tsx', 'export const F = () => <dialog></dialog>;\n');
    write('features/task/task-sections.tsx', 'export const T = () => <button type="button">x</button>;\n');
    expect(run().status).toBe(0);
    write('features/settings/folder-picker.tsx', 'export const F = () => <button type="button">x</button>;\n');
    write('features/task/task-sections.tsx', 'export const T = () => <dialog></dialog>;\n');
    const swapped = run();
    expect(swapped.status).toBe(1);
    expect(swapped.stdout).toContain('total_ocorrencias=2');
    write('features/settings/folder-picker.tsx', 'export const F = () => <dialog></dialog>;\n');
    write('features/task/task-sections.tsx', 'export const T = () => <button type="button">x</button>;\n');
    write('features/spec/spec-tasks.tsx', 'export const S = () => <button type="button">x</button>;\n');
    expect(run().status).toBe(1);
  });

  it('pasta inexistente sai com código 2', () => {
    const result = run(join(root, 'nao-existe'));
    expect(result.status).toBe(2);
    expect(result.stderr).toContain('uso:');
  });
});
