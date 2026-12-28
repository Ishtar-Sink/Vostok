// @vitest-environment node
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

const script = resolve(import.meta.dirname, 'print.mjs');
const page = '<!doctype html><meta charset="utf-8"><h1>Spec cancelada</h1><button>Retomar</button>';
let root = '';

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'print-companion-'));
});

afterEach(() => rmSync(root, { recursive: true, force: true }));

describe('acompanhante do print', () => {
  it('ct07 grava o acompanhante ao lado da imagem', { timeout: 60_000 }, () => {
    const html = join(root, 'tela.html');
    writeFileSync(html, page);
    execFileSync('node', [script, pathToFileURL(html).href, join(root, 'tela.png')], { stdio: 'pipe' });

    const companion = readFileSync(join(root, 'tela.estrutura.yml'), 'utf8');
    const [tree, text] = companion.split('texto: |\n');

    expect(tree.startsWith('arvore: |\n')).toBe(true);
    expect(tree).toContain('  - heading "Spec cancelada"');
    expect(tree).toContain('- button "Retomar"');
    expect(text).toContain('  Spec cancelada\n');
    expect(text).toContain('Retomar');
  });
});
