// Procura cor literal (hexadecimal, função de cor ou nome de cor) nas declarações de arquivos CSS,
// para garantir que as cores venham só dos tokens (`var(--...)`).
// Uso: node scripts/check-css-colors.mjs <arquivo.css>...
// Sai com 1 quando acha alguma cor literal, com 0 quando não acha e com 2 sem arquivos.
import { readFileSync } from 'node:fs';

const COLOR_NAMES = [
  'aliceblue', 'antiquewhite', 'aqua', 'aquamarine', 'azure', 'beige', 'bisque', 'black', 'blanchedalmond', 'blue',
  'blueviolet', 'brown', 'burlywood', 'cadetblue', 'chartreuse', 'chocolate', 'coral', 'cornflowerblue', 'cornsilk',
  'crimson', 'cyan', 'darkblue', 'darkcyan', 'darkgoldenrod', 'darkgray', 'darkgreen', 'darkgrey', 'darkkhaki',
  'darkmagenta', 'darkolivegreen', 'darkorange', 'darkorchid', 'darkred', 'darksalmon', 'darkseagreen', 'darkslateblue',
  'darkslategray', 'darkslategrey', 'darkturquoise', 'darkviolet', 'deeppink', 'deepskyblue', 'dimgray', 'dimgrey',
  'dodgerblue', 'firebrick', 'floralwhite', 'forestgreen', 'fuchsia', 'gainsboro', 'ghostwhite', 'gold', 'goldenrod',
  'gray', 'green', 'greenyellow', 'grey', 'honeydew', 'hotpink', 'indianred', 'indigo', 'ivory', 'khaki', 'lavender',
  'lavenderblush', 'lawngreen', 'lemonchiffon', 'lightblue', 'lightcoral', 'lightcyan', 'lightgoldenrodyellow',
  'lightgray', 'lightgreen', 'lightgrey', 'lightpink', 'lightsalmon', 'lightseagreen', 'lightskyblue',
  'lightslategray', 'lightslategrey', 'lightsteelblue', 'lightyellow', 'lime', 'limegreen', 'linen', 'magenta',
  'maroon', 'mediumaquamarine', 'mediumblue', 'mediumorchid', 'mediumpurple', 'mediumseagreen', 'mediumslateblue',
  'mediumspringgreen', 'mediumturquoise', 'mediumvioletred', 'midnightblue', 'mintcream', 'mistyrose', 'moccasin',
  'navajowhite', 'navy', 'oldlace', 'olive', 'olivedrab', 'orange', 'orangered', 'orchid', 'palegoldenrod',
  'palegreen', 'paleturquoise', 'palevioletred', 'papayawhip', 'peachpuff', 'peru', 'pink', 'plum', 'powderblue',
  'purple', 'rebeccapurple', 'red', 'rosybrown', 'royalblue', 'saddlebrown', 'salmon', 'sandybrown', 'seagreen',
  'seashell', 'sienna', 'silver', 'skyblue', 'slateblue', 'slategray', 'slategrey', 'snow', 'springgreen',
  'steelblue', 'tan', 'teal', 'thistle', 'tomato', 'turquoise', 'violet', 'wheat', 'white', 'whitesmoke', 'yellow',
  'yellowgreen',
];

const HEX = /#[0-9a-fA-F]{3,8}\b/;
const COLOR_FUNCTION = /\b(rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/i;
const COLOR_NAME = new RegExp(`(^|[^\\w-])(${COLOR_NAMES.join('|')})(?![\\w-])`, 'i');

const files = process.argv.slice(2);
if (files.length === 0) {
  console.error('uso: check-css-colors.mjs <arquivo.css>...');
  process.exit(2);
}

/** Troca os comentários por espaços, mantendo as quebras de linha para a contagem das linhas. */
function withoutComments(text) {
  return text.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, ' '));
}

function withoutVarsAndStrings(value) {
  let text = value.replace(/"[^"]*"|'[^']*'/g, '');
  while (/var\([^()]*\)/.test(text)) text = text.replace(/var\([^()]*\)/g, '');
  return text;
}

function hasLiteralColor(declaration) {
  const colon = declaration.indexOf(':');
  if (colon < 0) return false;
  const value = withoutVarsAndStrings(declaration.slice(colon + 1));
  return HEX.test(value) || COLOR_FUNCTION.test(value) || COLOR_NAME.test(value);
}

function lineAt(text, index) {
  return text.slice(0, index).split('\n').length;
}

function literalColors(file) {
  const text = withoutComments(readFileSync(file, 'utf8'));
  const found = [];
  for (const body of text.matchAll(/\{([^{}]*)\}/g)) {
    let offset = body.index + 1;
    for (const part of body[1].split(';')) {
      const start = offset + (part.length - part.trimStart().length);
      offset += part.length + 1;
      if (hasLiteralColor(part)) found.push({ line: lineAt(text, start), declaration: part.trim().replace(/\s+/g, ' ') });
    }
  }
  return found;
}

let total = 0;
for (const file of files) {
  const found = literalColors(file);
  for (const item of found) console.log(`cor literal em ${file}:${item.line}: ${item.declaration}`);
  console.log(`${file}: cores_literais=${found.length}`);
  total += found.length;
}
console.log(`total_cores_literais=${total}`);
process.exit(total > 0 ? 1 : 0);
