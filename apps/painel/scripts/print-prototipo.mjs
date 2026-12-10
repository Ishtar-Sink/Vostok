// Tira o print do protótipo A2 numa rota, largura e tema, para comparar com o print do painel.
// Uso: node scripts/print-prototipo.mjs <rota> <arquivo.png> <largura,altura> [claro|escuro]
// PROTO_ESTADO: valor (ex.: vazio) gravado em `S.demo` do protótipo antes do print.
import { chromium } from 'playwright';

const [route, output, size, themeName = 'claro'] = process.argv.slice(2);
if (!route || !output || !size) {
  console.error('uso: print-prototipo.mjs <rota> <arquivo.png> <largura,altura> [claro|escuro]');
  process.exit(2);
}
const [width, height] = size.split(',').map(Number);
const theme = themeName === 'escuro' ? 'dark' : 'light';
const url = new URL('../../../docs/estudos/prototipo-redesign-a2.html', import.meta.url).href + route;

const browser = await chromium.launch();
try {
  const context = await browser.newContext({ viewport: { width, height } });
  await context.addInitScript((value) => {
    localStorage['vostok-orbita-theme'] = JSON.stringify(value);
  }, theme);
  const page = await context.newPage();
  await page.goto(url, { waitUntil: 'networkidle' });
  const state = process.env.PROTO_ESTADO;
  if (state) await page.evaluate(`S.demo = ${JSON.stringify(state)}; render();`);
  await page.waitForTimeout(600);
  await page.screenshot({ path: output });
} finally {
  await browser.close();
}
