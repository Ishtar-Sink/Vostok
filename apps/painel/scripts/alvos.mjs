// Mede os alvos de toque da tela e grava, um por linha, os menores que 44 px.
// Uso: node scripts/alvos.mjs <url> <arquivo.txt> <largura,altura>
// Aplica PAINEL_STORAGE, PAINEL_DIGITAR e PAINEL_CLICAR como o print.mjs (digita e depois clica). Sai com 1 se houver alvo pequeno,
// depois de gravar o relatório.
import { writeFileSync } from 'node:fs';
import { chromium } from 'playwright';

const MIN = 44;
const [url, output, size = '400,860'] = process.argv.slice(2);
if (!url || !output) {
  console.error('uso: alvos.mjs <url> <arquivo.txt> [largura,altura]');
  process.exit(2);
}
const [width, height] = size.split(',').map(Number);

function measure(min) {
  const selector = 'button, a[href], input:not([type=hidden]), select, textarea, [role=switch], [role=radio], [role=button], summary';
  const found = [];
  let total = 0;
  for (const el of document.querySelectorAll(selector)) {
    const rect = el.getBoundingClientRect();
    if (rect.bottom + window.scrollY <= 0 || rect.right + window.scrollX <= 0) continue;
    if (!el.getClientRects().length || getComputedStyle(el).visibility === 'hidden') continue;
    if (rect.width === 1 || rect.height === 1) continue;
    total += 1;
    if (rect.width >= min && rect.height >= min) continue;
    const name = el.getAttribute('aria-label') || (el.textContent ?? '').trim().slice(0, 40) || el.parentElement?.id || '';
    found.push({ tag: el.tagName.toLowerCase(), name, w: Math.round(rect.width), h: Math.round(rect.height) });
  }
  return { found, total };
}

async function act(page, variable, perform) {
  for (const pair of (process.env[variable] ?? '').split(';;').filter(Boolean)) {
    const split = pair.lastIndexOf('::');
    const selector = variable === 'PAINEL_DIGITAR' ? pair.slice(0, split) : pair;
    const target = page.locator(selector).first();
    if ((await target.count()) === 0) {
      console.error(`seletor não encontrado: ${selector}`);
      process.exit(1);
    }
    await perform(target, pair.slice(split + 2));
    await page.waitForTimeout(300);
  }
}

const browser = await chromium.launch();
try {
  const context = await browser.newContext({ viewport: { width, height } });
  if (process.env.PAINEL_STORAGE) {
    await context.addInitScript((entries) => {
      for (const [key, value] of Object.entries(JSON.parse(entries))) localStorage.setItem(key, typeof value === 'string' ? value : JSON.stringify(value));
    }, process.env.PAINEL_STORAGE);
  }
  const page = await context.newPage();
  await page.goto(url, { waitUntil: 'networkidle' });
  const hash = new URL(url).hash.slice(1);
  if (hash) await page.locator(`[id="${hash}"]`).first().waitFor({ state: 'attached' }).catch(() => {});
  await act(page, 'PAINEL_DIGITAR', (target, text) => target.fill(text));
  await act(page, 'PAINEL_CLICAR', (target) => target.click());
  await page.waitForLoadState('networkidle');
  await page.waitForTimeout(500);
  const { found, total } = await page.evaluate(measure, MIN);
  const lines = found.map((item) => `alvo_pequeno=${item.tag}:${item.name}:${item.w}x${item.h}`);
  writeFileSync(output, [...lines, `alvos_medidos=${total}`, `alvos_pequenos=${found.length}`, ''].join('\n'));
  process.exitCode = found.length > 0 ? 1 : 0;
} finally {
  await browser.close();
}
