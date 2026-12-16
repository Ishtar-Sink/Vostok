// Fotografa telas do painel e as do protótipo do estudo na mesma largura, altura e tema, e grava tudo num PNG só:
// uma linha por rota e tema (claro e depois escuro), com "Tela real" à esquerda e "Estudo" à direita.
// Uso: node scripts/comparar-estudo.mjs <endereço do painel> <html do estudo> <arquivo.png> <largura,altura> "<rota do painel>=><rota do estudo>"...
// A captura espera o título, as leituras do painel e o fim das mudanças na tela, sem tempo fixo.
import { chromium } from 'playwright';

const [panel, study, output, size, ...routes] = process.argv.slice(2);
if (!panel || !study || !output || !/^\d+,\d+$/.test(size ?? '') || routes.length === 0) {
  console.error('uso: comparar-estudo.mjs <painel> <estudo.html> <arquivo.png> <largura,altura> "<rota do painel>=><rota do estudo>"...');
  process.exit(2);
}
const [width, height] = size.split(',').map(Number);
const THEMES = { light: 'claro', dark: 'escuro' };
const QUIET_FRAMES = 30;
const LOAD_LIMIT_MS = 15000;
const LOAD_ATTEMPTS = 5;

// O título visível não basta: a barra lateral, a faixa, as abas e a conexão ao vivo chegam depois dele.
async function settled(page) {
  await page.locator('h1:visible, h2:visible').first().waitFor({ timeout: LOAD_LIMIT_MS });
  await page.waitForFunction((frames) => {
    const now = document.body.innerHTML;
    // A conferência abre fora do #root, e o corpo inteiro do estudo traz os dados embutidos: só estes dois interessam.
    const parts = ['#root', 'section[aria-label="Conferência de evidências"]'];
    const text = parts.map((part) => document.querySelector(part)?.textContent ?? '').join(' ');
    const loading = /Carregando|Conectando|Nenhuma spec em andamento/.test(text);
    window.quietFrames = now === window.lastHtml && !loading ? (window.quietFrames ?? 0) + 1 : 0;
    window.lastHtml = now;
    return window.quietFrames >= frames;
  }, QUIET_FRAMES, { timeout: LOAD_LIMIT_MS });
}

// O servidor do painel às vezes deixa uma leitura sem resposta, e a tela sai sem contador ou com as cores padrão:
// só vale a carga com todas as leituras respondidas, e recarregar solta a presa.
async function open(page, url) {
  for (let attempt = 1; ; attempt += 1) {
    try {
      await (attempt === 1 ? page.goto(url) : page.reload());
      await page.waitForLoadState('networkidle', { timeout: LOAD_LIMIT_MS });
      return await settled(page);
    } catch (error) {
      if (attempt === LOAD_ATTEMPTS) throw error;
      console.error(`carga ${attempt} de ${url.split('#')[0]} não terminou; recarregando`);
    }
  }
}

async function shoot(browser, url, theme) {
  const context = await browser.newContext({ viewport: { width, height }, reducedMotion: 'reduce' });
  await context.addInitScript((value) => {
    localStorage.setItem('vostok-tema', value);
    localStorage.setItem('proto-ux-tema', value);
  }, theme);
  const page = await context.newPage();
  await open(page, url);
  const image = await page.screenshot({ animations: 'disabled' });
  await context.close();
  return `data:image/png;base64,${image.toString('base64')}`;
}

const figure = (label, source) => `<figure><figcaption>${label}</figcaption><img src="${source}" width="${width}" height="${height}"></figure>`;

const browser = await chromium.launch();
try {
  const rows = [];
  for (const route of routes) {
    const [panelRoute, studyRoute] = route.split('=>');
    for (const theme of Object.keys(THEMES)) {
      const real = figure(`Tela real · ${panelRoute} · ${THEMES[theme]}`, await shoot(browser, `${panel}${panelRoute}`, theme));
      const base = figure(`Estudo · ${studyRoute} · ${THEMES[theme]}`, await shoot(browser, `${study}#${studyRoute}`, theme));
      rows.push(`<section>${real}${base}</section>`);
    }
  }
  const page = await browser.newPage({ viewport: { width: 2 * (width + 24) + 24, height } });
  await page.setContent(`<style>
    body { margin: 0 24px 24px; background: #767676; font: 600 18px sans-serif; color: #fff; }
    section { display: flex; gap: 24px; } figure { margin: 0; } figcaption { padding: 16px 0 12px; } img { display: block; }
  </style>${rows.join('')}`);
  await page.screenshot({ path: output, fullPage: true });
} finally {
  await browser.close();
}
