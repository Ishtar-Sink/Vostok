// Procura, nas telas do painel, controle cru (botão, campo, seleção, área de texto, janela e grupo de campos)
// e estilo que repete um componente de `ui`, para garantir que as telas só usem os componentes de `ui`.
// Uso: node scripts/check-telas-so-ui.mjs <pasta-src>
// Sai com 1 quando acha alguma ocorrência, com 0 quando não acha e com 2 sem a pasta ou sem as pastas das telas.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join, relative } from 'node:path';

const SCREEN_FOLDERS = ['features', 'layout', 'shared'];
const RAW_CONTROL = /<(button|input|select|textarea|dialog|fieldset)(\s|>|$)/;
const COMPONENT_NAMES =
  'button|btn|chip|badge|pill|tag|toggle|switch|tab|tabs|dialog|modal|popover|tooltip|callout|toast|alert|notice|input|select|checkbox|textarea|card';
const COMPONENT_SELECTOR = new RegExp(`^\\.(${COMPONENT_NAMES})(?![A-Za-z0-9_-])`);

const ALLOWED = {
  // não há componente de `ui` para cor
  'features/settings/fields/color-input.tsx': ['input'],
  // grupos das configurações
  'features/settings/fields/composite-input.tsx': ['fieldset'],
  // o `Dialog` impõe título, espaço interno e rodapé próprios, e a janela de pastas tem cabeçalho com o caminho, lista e rodapé com bordas
  'features/settings/folder-picker.tsx': ['dialog'],
  // a classe global `ref` é o gancho do popover de referências, dentro do texto
  'features/task/task-sections.tsx': ['button'],
};

const root = process.argv[2];
if (!root || SCREEN_FOLDERS.some((folder) => !existsSync(join(root, folder)))) {
  console.error('uso: check-telas-so-ui.mjs <pasta-src>');
  process.exit(2);
}

function isIgnored(name) {
  return name.endsWith('.test.tsx') || name.endsWith('.test.ts') || name === 'demo.tsx';
}

function filesIn(folder) {
  const found = [];
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) {
      if (entry.name !== 'ui') found.push(...filesIn(path));
    } else if (!isIgnored(entry.name) && (entry.name.endsWith('.tsx') || entry.name.endsWith('.module.css'))) {
      found.push(path);
    }
  }
  return found;
}

function withoutComments(text) {
  return text.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, ' '));
}

function rawControls(file, text) {
  const allowed = ALLOWED[file] ?? [];
  const found = [];
  text.split('\n').forEach((line, index) => {
    const tag = RAW_CONTROL.exec(line)?.[1];
    if (tag && !allowed.includes(tag)) found.push(`controle cru em ${file}:${index + 1}: ${tag}`);
  });
  return found;
}

function repeatedStyles(file, text) {
  const found = [];
  const clean = withoutComments(text);
  for (const rule of clean.matchAll(/([^{}]+)\{/g)) {
    const line = clean.slice(0, rule.index + (rule[1].length - rule[1].trimStart().length)).split('\n').length;
    for (const selector of rule[1].split(',')) {
      const name = COMPONENT_SELECTOR.exec(selector.trim())?.[0];
      if (name) found.push(`estilo repete componente em ${file}:${line}: ${name}`);
    }
  }
  return found;
}

const findings = [];
for (const folder of SCREEN_FOLDERS) {
  for (const path of filesIn(join(root, folder))) {
    const file = relative(root, path).split('\\').join('/');
    const text = readFileSync(path, 'utf8');
    findings.push(...(file.endsWith('.tsx') ? rawControls(file, text) : repeatedStyles(file, text)));
  }
}

for (const finding of findings) console.log(finding);
console.log(`total_ocorrencias=${findings.length}`);
process.exit(findings.length > 0 ? 1 : 0);
