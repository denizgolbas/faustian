// cbs19b: kapalı beta ekran görüntüleri. Onaylı tasarımı (pano A, nötr koyu yüzey) görünmez Chromium'da 2x çizer,
// üç işletim sistemi için çerçeveyi HTML/CSS/SVG ile çevresine çizer (gerçek işletim sistemi görüntüsü, logo ya da yeni yazı tipi yok).
// Kullanım: node frame.mjs [--screen a,b] [--os mac,win,linux] [--out dir]   (varsayılan out: design/shots-raw/screenshots, git dışı)
// Sonra: python3 pack-screenshots.py → design/screenshots/<ekran>.<tema>.<dil>.<os>.webp
import { chromium } from 'playwright';
import { mkdirSync, readFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { dirname, join } from 'node:path';
import { catalogue, url } from './shoot.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const design = join(here, '..');
export const OSES = ['mac', 'win', 'linux'];
export const COMBOS = [['dark', 'tr'], ['light', 'en']]; // depodaki görüntülerle aynı eşleme
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i > 0 ? process.argv[i + 1] : d; };

// Ekran listesi: design/screenshots.txt (beta için seçilen ekranlar); her kimlik tasarım kataloğunda olmalı.
export function listedScreens() {
  return readFileSync(join(design, 'screenshots.txt'), 'utf8').split('\n').map(l => l.trim()).filter(l => l && !l.startsWith('#'));
}
export async function screenIds(page) {
  const cat = new Set((await catalogue(page)).filter(s => !s.hidden).map(s => s.id));
  const ids = listedScreens();
  const bad = ids.filter(i => !cat.has(i));
  if (bad.length) throw new Error('screenshots.txt: katalogda olmayan ekran: ' + bad.join(', '));
  return ids;
}

// Pencere çubuğu işletim sistemine göre: macOS'ta tasarımın kendi üç noktası kalır; Windows ve Linux'ta sağa kendi çizimimiz konur.
const CAPTION = {
  win: `<div class="oscap os-win" aria-hidden="true">
    <svg viewBox="0 0 46 40" width="46" height="40"><path d="M18 20.5h10" stroke="currentColor" stroke-width="1" fill="none"/></svg>
    <svg viewBox="0 0 46 40" width="46" height="40"><rect x="18.5" y="15.5" width="9" height="9" rx="1" stroke="currentColor" stroke-width="1" fill="none"/></svg>
    <svg viewBox="0 0 46 40" width="46" height="40"><path d="M18 15l10 10M28 15L18 25" stroke="currentColor" stroke-width="1" fill="none"/></svg></div>`,
  linux: `<div class="oscap os-linux" aria-hidden="true">
    <svg viewBox="0 0 28 28" width="28" height="28"><circle cx="14" cy="14" r="12" fill="currentColor" opacity=".12"/><path d="M9.5 18.5h9" stroke="currentColor" stroke-width="1.5" fill="none"/></svg>
    <svg viewBox="0 0 28 28" width="28" height="28"><circle cx="14" cy="14" r="12" fill="currentColor" opacity=".12"/><rect x="9.5" y="9.5" width="9" height="9" rx="1" stroke="currentColor" stroke-width="1.5" fill="none"/></svg>
    <svg viewBox="0 0 28 28" width="28" height="28"><circle cx="14" cy="14" r="12" fill="currentColor" opacity=".12"/><path d="M10 10l8 8M18 10l-8 8" stroke="currentColor" stroke-width="1.5" fill="none"/></svg></div>`,
};
const CAP_CSS = `.oscap{display:flex;align-items:center;flex:none;color:var(--tx-2)} .oscap.os-linux{gap:6px;padding:0 4px 0 8px} .oscap.os-win{margin-right:calc(var(--s2)*-1)} .oscap svg{display:block}`;

async function shootWindow(page, os, q) {
  await page.goto(url(q));
  await page.waitForSelector('body[data-ready="1"]');
  if (os !== 'mac') await page.evaluate(([cap, css]) => {
    const tb = document.querySelector('.titlebar'); if (!tb) return;
    const st = document.createElement('style'); st.textContent = css; document.head.appendChild(st);
    tb.querySelector('.lights')?.remove();
    tb.insertAdjacentHTML('beforeend', cap);
    const first = tb.firstElementChild; if (first) first.style.marginLeft = '0';
  }, [CAPTION[os], CAP_CSS]);
  return page.screenshot();
}

const PAD = 24; // pencerenin çevresindeki masaüstü payı (CSS px)
const DSF = 1.75; // (1440 + 2·24) · 1.75 = 2604 px genişlik (≥ 2560); dosya boyu küçük kalsın diye 2x değil
function frameHtml(png, os, theme) {
  const dark = theme === 'dark';
  const bg = dark ? 'radial-gradient(120% 120% at 20% 0%, #2a2c38 0%, #14151b 70%)' : 'radial-gradient(120% 120% at 20% 0%, #eef0f7 0%, #c9cdda 75%)';
  const radius = { mac: 12, win: 8, linux: 14 }[os];
  const ring = dark ? 'rgba(255,255,255,.14)' : 'rgba(0,0,0,.22)';
  const shadow = os === 'linux'
    ? `0 18px 48px rgba(0,0,0,${dark ? .6 : .3}), 0 2px 8px rgba(0,0,0,.35)`
    : `0 22px 60px rgba(0,0,0,${dark ? .65 : .32}), 0 3px 10px rgba(0,0,0,.3)`;
  return `<!doctype html><meta charset="utf-8"><style>
    html,body{margin:0}
    body{width:${1440 + 2 * PAD}px;height:${900 + 2 * PAD}px;background:${bg};display:grid;place-items:center}
    .w{width:1440px;height:900px;border-radius:${radius}px;overflow:hidden;box-shadow:${shadow},0 0 0 1px ${ring};background:#000}
    .w img{display:block;width:1440px;height:900px}
  </style><div class="w"><img src="data:image/png;base64,${png.toString('base64')}"></div>`;
}

async function main() {
  const browser = await chromium.launch({ headless: true });
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: DSF, reducedMotion: 'reduce' });
  const page = await ctx.newPage();
  const fctx = await browser.newContext({ viewport: { width: 1440 + 2 * PAD, height: 900 + 2 * PAD }, deviceScaleFactor: DSF });
  const fpage = await fctx.newPage();
  const ids = await screenIds(page);
  const screens = arg('screen') ? arg('screen').split(',') : ids;
  const oses = arg('os') ? arg('os').split(',') : OSES;
  const out = arg('out', join(design, 'shots-raw', 'screenshots'));
  mkdirSync(out, { recursive: true });
  let n = 0;
  for (const id of screens) for (const [theme, lang] of COMBOS) for (const os of oses) {
    const win = await shootWindow(page, os, `screen=${id}&state=normal&theme=${theme}&lang=${lang}&notes=off`);
    await fpage.setContent(frameHtml(win, os, theme));
    await fpage.locator('body').screenshot({ path: join(out, `${id}.${theme}.${lang}.${os}.png`) });
    n++;
  }
  await browser.close();
  console.log(`${n} çerçeveli görüntü → ${out}`);
}
if (import.meta.url === pathToFileURL(process.argv[1]).href) main().catch(e => { console.error(e); process.exit(1); });
