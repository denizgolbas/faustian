// Denetimin kendisini sınar: bilinen bozukluklar maketin üstüne enjekte edilir, check.mjs'in denetimleri her birinde
// beklenen türde hata vermeli; aynı sayfa bozulmadan önce o türde hata vermemeli. Biri yeşil kalırsa çıkış 1.
// Dosyaya dokunmaz: bozulmalar tarayıcıda (CSS/JS) ya da geçici kopyalarda yapılır.
// Kullanım: node selftest.mjs
import { chromium } from 'playwright';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { url } from './shoot.mjs';
import { newAuditPage, auditPage, pageFailures } from './check.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const design = join(here, '..');

// [ad, sayfa, beklenen hata türü, bozulma (CSS ya da sayfada çalışan JS)]
const CASES = [
  ['belirgin olmayan yazı rengi', 'screen=pano&state=normal&theme=dark&lang=tr', 'kontrast', { css: '.canvas-bar .title { color: #3a3a40 !important; }' }],
  ['yazıyı soldurulan maske (mask-image)', 'screen=odak&state=cok&theme=dark&lang=tr', 'kontrast', { css: '.chat { -webkit-mask-image: linear-gradient(to bottom, transparent 0, #000 160px) !important; mask-image: linear-gradient(to bottom, transparent 0, #000 160px) !important; }' }],
  ['yazının üstüne binen yarı saydam örtü', 'screen=pano&state=normal&theme=light&lang=en', 'kontrast', { js: `const d = document.createElement('div'); d.style.cssText = 'position:fixed;left:300px;top:90px;width:700px;height:300px;background:rgba(255,255,255,.7);z-index:50;pointer-events:none'; document.body.appendChild(d);` }],
  ['saydamlık (opacity .3)', 'screen=bekleyenler&state=normal&theme=dark&lang=tr', 'kontrast', { css: '.canvas-bar { opacity: .3 !important; }' }],
  ['yazının üstüne düşen gölge', 'screen=onizleme-telefon&state=normal&theme=dark&lang=tr', 'kontrast', { css: '.ph-cap { position: static !important; z-index: auto !important; background: none !important; } .dev { box-shadow: 0 50px 30px 20px rgba(0,0,0,.55) !important; }' }],
  ['açık renk degrade zemin', 'screen=pano&state=normal&theme=dark&lang=tr', 'kontrast', { css: '.canvas-bar { background: linear-gradient(90deg, #ddd, #fff) !important; }' }],
  ['silik yer tutucu (placeholder)', 'screen=yeni-ajan&state=cok&theme=dark&lang=tr', 'kontrast', { css: '::placeholder { color: #2a2a2e !important; }' }],
  ['görünmeyen odak halkası', 'screen=pano&state=normal&theme=dark&lang=tr', 'odak', { css: ':focus-visible { outline-color: #1a1a1e !important; }' }],
  ['odak halkası hiç yok', 'screen=ayarlar&state=normal&theme=light&lang=en', 'odak', { css: ':focus-visible { outline: none !important; }' }],
  ['pozitif tabindex', 'screen=pano&state=normal&theme=dark&lang=tr', 'klavye', { js: `document.querySelector('.canvas button').setAttribute('tabindex', '5');` }],
  ['kip açık, arkası inert değil', 'screen=yeni-ajan&state=normal&theme=dark&lang=tr', 'klavye', { js: `document.querySelectorAll('[inert]').forEach(e => e.removeAttribute('inert'));` }],
  ['sekme listesinde her sekme ayrı Tab durağı', 'screen=kod&state=normal&theme=dark&lang=tr', 'klavye', { js: `document.querySelectorAll('[role=tab]').forEach(e => e.setAttribute('tabindex', '0'));` }],
  ['F6 bölgeleri ekrandaki sırayla değil (ray CSS ile sağa)', 'screen=ajanlar&state=normal&theme=dark&lang=tr', 'klavye', { css: '.win-body { grid-template-columns: minmax(0,1fr) var(--h-rail) !important; } .win-body > .rail { order: 2; }' }],
  ['ray etiketi uzadı, ray kenarında kesildi (… yok)', 'screen=pano&state=normal&theme=dark&lang=tr', 'kırpma', { js: `const n = [...document.querySelectorAll('.rail .nav span')].find(e => /Bekleyenler/.test(e.textContent)); n.textContent = 'Bekleyenler ve senden cevap bekleyen bütün işler';` }],
  ['düğme dikeyde kesildi', 'screen=pano&state=normal&theme=dark&lang=tr', 'kırpma', { css: '.btn { height: 14px !important; overflow: hidden !important; }' }],
  ['düğme yazısı düğmeden taştı', 'screen=pano&state=normal&theme=dark&lang=tr', 'kırpma', { css: '.btn { width: 30px !important; overflow: visible !important; }' }],
  ['eylem adı üç noktayla kesildi', 'screen=yeni-ajan&state=normal&theme=dark&lang=tr', 'kırpma', { css: '.dialog-f .btn > span { display: block; max-width: 22px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }' }],
  ['düğmenin yazısı tamamen kesildi', 'screen=yeni-ajan&state=normal&theme=dark&lang=tr', 'kırpma', { css: '.dialog-f .btn { max-width: 40px !important; overflow: hidden !important; }' }],
  ['yazı zeminle aynı renk (hiç görünmüyor)', 'screen=pano&state=normal&theme=dark&lang=tr', 'kontrast', { css: '.canvas-bar .title { color: var(--bg-1) !important; }' }],
  ['simge düğmesinin adı silindi', 'screen=pano&state=normal&theme=dark&lang=tr', 'ad', { js: `document.querySelectorAll('.ibtn').forEach(e => { e.removeAttribute('aria-label'); e.removeAttribute('title'); });` }],
  ['ekrandaki tuş KLAVYE.md\'de yok', 'screen=kod&state=cok&theme=dark&lang=tr', 'tuş', { js: `const k = document.querySelector('.kbd'); k.textContent = '⌘⇧.';` }],
  ['aria-keyshortcuts görünen tuştan farklı', 'screen=pano&state=normal&theme=dark&lang=tr', 'tuş', { js: `document.querySelector('[aria-keyshortcuts="Meta+N"]').setAttribute('aria-keyshortcuts', 'Meta+Shift+N');` }],
  ['düğme yazısında KLAVYE.md\'de olmayan tuş', 'screen=ice-aktarma&state=normal&theme=dark&lang=tr', 'tuş', { js: `const b = [...document.querySelectorAll('.btn > span')].find(e => /taşı/.test(e.textContent)); b.textContent = '⌥⌘G tuşuna taşı';` }],
  ['düz cümlede KLAVYE.md\'de olmayan tuş', 'screen=pano&state=normal&theme=dark&lang=tr', 'tuş', { js: `const p = document.createElement('p'); p.textContent = 'Hepsini görmek için ⌘⇧U kullan.'; document.querySelector('main').append(p);` }],
  ['KLAVYE.md\'de yalnız "kullanılmaz" diye geçen ⌘0', 'screen=pano&state=normal&theme=dark&lang=tr', 'tuş', { js: `const k = document.createElement('kbd'); k.className = 'kbd'; k.textContent = '⌘0'; document.querySelector('main').append(k);` }],
  ['KLAVYE.md\'de yalnız "kullanılmaz" diye geçen ⌥⌘D, düğme yazısında', 'screen=kod&state=hata&theme=dark&lang=tr', 'tuş', { js: `const b = [...document.querySelectorAll('.btn > span')].find(e => /Farkı göster/.test(e.textContent)); b.textContent = 'Farkı göster (⌥⌘D)';` }],
  ['anahtarın adı silindi', 'screen=ayarlar&state=normal&theme=dark&lang=tr', 'ad', { js: `document.querySelectorAll('[role=switch]').forEach(e => e.removeAttribute('aria-label'));` }],
];

async function pageCase(page, cdp, q, mut) {
  await page.goto(url(q));
  await page.waitForSelector('body[data-ready="1"]');
  if (mut) {
    if (mut.css) await page.addStyleTag({ content: mut.css });
    if (mut.js) await page.evaluate(mut.js);
    await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  }
  const r = await auditPage(page, cdp, { pixels: true, focus: true });
  return pageFailures(r, q);
}

async function main() {
  const rows = [];
  // dosya düzeyi: belirteçler (geçici kopyalarla)
  {
    const dir = mkdtempSync(join(tmpdir(), 'k4self-'));
    const f = join(dir, 'tokens.css');
    writeFileSync(f, readFileSync(join(design, 'tokens.css'), 'utf8').replace('--tx-2:', '--tx-2: #777; --x:'));
    let red = false;
    try { execFileSync(process.execPath, [join(here, 'tokens.mjs'), '--check'], { env: { ...process.env, FAUSTIAN_TOKENS_CSS: f }, stdio: 'pipe' }); } catch { red = true; }
    let cleanRed = false;
    try { execFileSync(process.execPath, [join(here, 'tokens.mjs'), '--check'], { stdio: 'pipe' }); } catch { cleanRed = true; }
    rows.push({ name: 'tokens.css elle düzenlendi (üretimden saptı)', red, clean: !cleanRed });
    rmSync(dir, { recursive: true, force: true });
  }
  {
    const dir = mkdtempSync(join(tmpdir(), 'k4self-'));
    const T = JSON.parse(readFileSync(join(design, 'tokens', 'tokens.json'), 'utf8'));
    T.color.dark['tx-2'] = '#55555c';
    const f = join(dir, 'tokens.json');
    writeFileSync(f, JSON.stringify(T));
    let red = false;
    try { execFileSync(process.execPath, [join(here, 'token-contrast.mjs')], { env: { ...process.env, FAUSTIAN_TOKENS_JSON: f }, stdio: 'pipe' }); } catch { red = true; }
    let cleanRed = false;
    try { execFileSync(process.execPath, [join(here, 'token-contrast.mjs')], { stdio: 'pipe' }); } catch { cleanRed = true; }
    rows.push({ name: 'belirteç rengi zayıfladı (koyu tx-2)', red, clean: !cleanRed });
    rmSync(dir, { recursive: true, force: true });
  }

  const browser = await chromium.launch({ headless: true });
  const { page, cdp } = await newAuditPage(browser);
  const baseline = new Map();
  for (const [name, q, kind, mut] of CASES) {
    if (!baseline.has(q)) baseline.set(q, await pageCase(page, cdp, q, null));
    const before = baseline.get(q).filter(f => f.kind === kind);
    const after = (await pageCase(page, cdp, q, mut)).filter(f => f.kind === kind);
    rows.push({ name, kind, red: after.length > before.length, clean: before.length === 0, sample: after[0] ? after[0].what.slice(0, 110) : '' });
  }
  await browser.close();

  let bad = 0;
  for (const r of rows) {
    const ok = r.red && r.clean;
    if (!ok) bad++;
    console.log(`${ok ? 'kırmızı ✓' : 'YEŞİL KALDI ✗'}  ${r.name}${r.kind ? ` [${r.kind}]` : ''}${r.clean ? '' : ' (bozulmadan önce de hata vardı)'}${r.sample ? `\n            ${r.sample}` : ''}`);
  }
  console.log(JSON.stringify({ cases: rows.length, red: rows.filter(r => r.red && r.clean).length, stayedGreen: bad }));
  process.exit(bad ? 1 : 0);
}

main().catch(e => { console.error(e); process.exit(2); });
