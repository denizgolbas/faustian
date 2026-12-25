// cbs19b: kapalı beta ekran görüntüleri. Onaylı tasarımı (pano A, nötr koyu yüzey) görünmez Chromium'da 2x çizer,
// üç işletim sistemi için çerçeveyi HTML/CSS/SVG ile çevresine çizer (gerçek işletim sistemi görüntüsü, logo ya da yeni yazı tipi yok).
// Kullanım: node frame.mjs [--screen a,b] [--os mac,win,linux] [--out dir]   (varsayılan out: design/shots-raw/screenshots, git dışı)
// Sonra: python3 pack-screenshots.py → design/screenshots/<ekran>.<tema>.<dil>.<os>.webp
import { chromium } from 'playwright';
import { mkdirSync, readFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { dirname, join } from 'node:path';
import { catalogue, url } from './shoot.mjs';
import { clipCheck } from './probes.mjs';
import { textToWin } from './keymap-os.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const design = join(here, '..');
export const OSES = ['mac', 'win', 'linux'];
export const COMBOS = [['dark', 'tr'], ['light', 'en']]; // depodaki görüntülerle aynı eşleme
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i > 0 ? process.argv[i + 1] : d; };

// Ekran listesi: design/screenshots.txt. "id" = görüntüsü alınır; "-id" = bilerek dışarıda. Tasarım kataloğundaki her ekran ikisinden birinde olmalı
// (check-screenshots.mjs): yeni ekran eklenince karar verilmeden yeşil olmaz.
export function readList(file = join(design, 'screenshots.txt')) {
  const include = [], exclude = [];
  for (const l of readFileSync(file, 'utf8').split('\n').map(x => x.trim()).filter(x => x && !x.startsWith('#'))) (l.startsWith('-') ? exclude : include).push(l.replace(/^-/, ''));
  return { include, exclude };
}
export async function screenIds(page) {
  const cat = new Set((await catalogue(page)).filter(s => !s.hidden).map(s => s.id));
  const ids = readList().include;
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

// Windows ve Linux çerçevelerinde macOS'un sistem yazı tipi (SF) görünmesin: serbest lisanslı yedek (Noto Sans, SIL OFL; tools/fonts/KAYNAK.md).
const fontCss = () => {
  const f = n => pathToFileURL(join(here, 'fonts', n)).href;
  return `@font-face{font-family:"Noto Sans";src:url("${f('NotoSans-VF.woff')}") format("woff");font-weight:100 900}
@font-face{font-family:"Noto Sans Mono";src:url("${f('NotoSansMono-VF.woff')}") format("woff");font-weight:100 900}
@font-face{font-family:"Noto Sans Math";src:url("${f('NotoSansMath-arrows.woff')}") format("woff");font-weight:100 900}
:root{--font-ui:"Noto Sans","Noto Sans Math",sans-serif;--font-mono:"Noto Sans Mono","Noto Sans Math",monospace}`;
};

// Görünen yazıdaki ve title/placeholder'daki mac tuşları (⌘ ⌥ ⌃ ⇧) → KLAVYE.md'nin Windows/Linux karşılıkları (keymap-os.mjs).
const MODS_RE = '[⌃⌥⇧⌘]';
async function platformKeys(page) {
  const strings = await page.evaluate(re => {
    const R = new RegExp(re), out = new Set();
    const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n; (n = w.nextNode());) if (R.test(n.data)) out.add(n.data);
    for (const el of document.querySelectorAll('[title],[placeholder]')) for (const a of ['title', 'placeholder']) { const v = el.getAttribute(a); if (v && R.test(v)) out.add(v); }
    return [...out];
  }, MODS_RE);
  const map = Object.fromEntries(strings.map(x => [x, textToWin(x)]));
  await page.evaluate(([m, re]) => {
    const R = new RegExp(re), w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n; (n = w.nextNode());) if (m[n.data] !== undefined) n.data = m[n.data];
    for (const el of document.querySelectorAll('[title],[placeholder]')) for (const a of ['title', 'placeholder']) { const v = el.getAttribute(a); if (v && m[v] !== undefined) el.setAttribute(a, m[v]); }
  }, [map, MODS_RE]);
  const left = await page.evaluate(re => { const R = new RegExp(re); const o = []; const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT); for (let n; (n = w.nextNode());) if (R.test(n.data) && !n.parentElement.closest('.sr-only,script,style')) o.push(n.data.trim().slice(0, 40)); return o; }, MODS_RE);
  if (left.length) throw new Error('çevrilmemiş mac tuşu kaldı: ' + left.join(' | '));
  return strings.length;
}

/** Windows/Linux sayfasında görünen yazıyı çizen bütün yazı tipi aileleri izinli olanlarda mı. Başka bir aile (macOS'un Lucida Grande'si,
 *  SF, Segoe UI, sistem yedeği) bir glif çizdiyse hata verir. allowed: izinli ailelerin adları (yazı tipi dosyasındaki ad). */
export const ALLOWED_FAMILIES = ['Noto Sans', 'Noto Sans Mono', 'Noto Sans Math'];
export async function checkFonts(page, allowed = ALLOWED_FAMILIES) {
  await page.evaluate(() => { // doğrudan metni olan her öğeyi işaretle (CDP ile toplu sorgulanır)
    for (const el of document.body.querySelectorAll('*')) {
      if (el.closest('script,style')) continue;
      if ([...el.childNodes].some(c => c.nodeType === 3 && c.data.trim())) el.setAttribute('data-ft', '1');
    }
  });
  const cdp = await page.context().newCDPSession(page);
  try {
    await cdp.send('DOM.enable'); await cdp.send('CSS.enable');
    const { root } = await cdp.send('DOM.getDocument', { depth: 0 });
    const { nodeIds } = await cdp.send('DOM.querySelectorAll', { nodeId: root.nodeId, selector: '[data-ft]' });
    // Yazı tipi yüklenir yüklenmez ilk ölçüm eski yerleşimi görebilir; gerçek bir yedek yazı tipi tekrarda da sürer, o yüzden üç denemeden sonra hata.
    let total, foreign;
    for (let attempt = 0; attempt < 3; attempt++) {
      await page.evaluate(() => document.fonts.ready.then(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))));
      await page.waitForTimeout(150);
      total = new Map();
      for (const nodeId of nodeIds) {
        const { fonts } = await cdp.send('CSS.getPlatformFontsForNode', { nodeId });
        for (const f of fonts) total.set(f.familyName, (total.get(f.familyName) || 0) + f.glyphCount);
      }
      foreign = [...total].filter(([n]) => !allowed.includes(n));
      if (!foreign.length) break;
    }
    if (foreign.length) throw new Error('izinli olmayan yazı tipi ailesi glif çizdi: ' + foreign.map(([n, c]) => `${n} (${c} glif)`).join(', '));
    return Object.fromEntries(total);
  } finally { await cdp.detach(); }
}

export async function preparePage(page, os, q) {
  await page.goto(url(q));
  await page.waitForSelector('body[data-ready="1"]');
  if (os !== 'mac') {
    await page.addStyleTag({ content: fontCss() });
    await page.evaluate(() => Promise.all(['400', '500', '600', '700'].flatMap(w => [`${w} 13px "Noto Sans"`, `${w} 13px "Noto Sans Mono"`, `${w} 13px "Noto Sans Math"`].map(f => document.fonts.load(f, 'AİıĞğ₺0↑'))).concat([document.fonts.ready])));
    await platformKeys(page);
  }
}

async function shootWindow(page, os, q) {
  await preparePage(page, os, q);
  if (os !== 'mac') await page.evaluate(([cap, css]) => {
    const tb = document.querySelector('.titlebar'); if (!tb) return;
    const st = document.createElement('style'); st.textContent = css; document.head.appendChild(st);
    tb.querySelector('.lights')?.remove();
    tb.insertAdjacentHTML('beforeend', cap);
    const first = tb.firstElementChild; if (first) first.style.marginLeft = '0';
  }, [CAPTION[os], CAP_CSS]);
  if (os !== 'mac') await checkFonts(page); // yedek yazı tipine düşen glif varsa hata
  const clips = await page.evaluate(clipCheck); // üç noktayla kesilen eylem adı, taşan yazı (Ctrl+Shift+… daha geniş olduğu için)
  if (clips.length) throw new Error(`kırpma (${os}, ${q}): ` + clips.map(c => `${c.why}: "${c.text}"`).join(' | '));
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
