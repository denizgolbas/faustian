// Denetimin kendisini sınar: bilinen bozukluklar maketin üstüne enjekte edilir, check.mjs'in denetimleri her birinde
// beklenen türde hata vermeli; aynı sayfa bozulmadan önce o türde hata vermemeli. Biri yeşil kalırsa çıkış 1.
// Dosyaya dokunmaz: bozulmalar tarayıcıda (CSS/JS) ya da geçici kopyalarda yapılır.
// Kullanım: node selftest.mjs
import { chromium } from 'playwright';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { open, url } from './shoot.mjs';
import { checkShots } from './check-shots.mjs';
import { newAuditPage, auditPage, pageFailures, pseudoTranslated } from './check.mjs';
import { createRequire } from 'node:module';
import { lintComponents } from './lint-components.mjs';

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
  // --- 0mf43w: bileşen kataloğu ---
  ['katalog: bir durum çizilmedi (varsayılan, "na" yok)', 'screen=katalog&state=girdiler&theme=dark&lang=tr', 'durum', { js: `document.querySelector('td[data-component="toggle"][data-state="pressed"]').innerHTML = '';` }],
  ['katalog: üzerinde kuralı silindi (hover = varsayılan)', 'screen=katalog&state=dugmeler&theme=dark&lang=tr', 'durum', { css: '.btn:not(.primary):not(.ghost):not(.danger):not(.err):hover { background: var(--bg-3) !important; border-color: var(--line-2) !important; }' }],
  ['katalog: basılı kuralı silindi (pressed = hover)', 'screen=katalog&state=dugmeler&theme=dark&lang=tr', 'durum', { css: '.chip:is(button):active { background: var(--bg-4) !important; box-shadow: none !important; }' }],
  ['katalog: devre dışı görünmüyor (disabled = varsayılan)', 'screen=katalog&state=dugmeler&theme=dark&lang=tr', 'durum', { css: '.ibtn[aria-disabled="true"] { color: var(--tx-2) !important; }' }],
  ['katalog: odak halkası yok', 'screen=katalog&state=dugmeler&theme=light&lang=en', 'odak', { css: ':focus-visible, .is-focus { outline: none !important; }' }],
  ['katalog: odak halkası zeminde seçilmiyor', 'screen=katalog&state=dugmeler&theme=dark&lang=tr', 'odak', { css: ':focus-visible { outline-color: #1a1a1e !important; }' }],
  ['katalog: hata yalnız renk (ikon ve yazı yok)', 'screen=katalog&state=girdiler&theme=dark&lang=tr', 'durum', { js: `document.querySelector('td[data-component="toggle"][data-state="error"] .help').remove();` }],
  ['katalog: bir örnekte test_id yok', 'screen=katalog&state=dugmeler&theme=dark&lang=tr', 'test_id', { js: `document.querySelector('[data-test-id="katalog.button-ghost.hover"]').removeAttribute('data-test-id');` }],
  ['katalog: etkileşimli öğe test_id\'siz eklendi', 'screen=katalog&state=gezinme&theme=dark&lang=tr', 'test_id', { js: `const b = document.createElement('button'); b.textContent = 'Yeni'; document.querySelector('.cat').append(b);` }],
  ['katalog: test_id deseni bozuk (Büyük_Harf)', 'screen=katalog&state=dugmeler&theme=dark&lang=tr', 'test_id', { js: `document.querySelector('[data-test-id="katalog.button.default"]').setAttribute('data-test-id', 'Katalog_Button');` }],
  ['katalog: iki öğede aynı test_id', 'screen=katalog&state=dugmeler&theme=dark&lang=tr', 'test_id', { js: `document.querySelector('[data-test-id="katalog.button.hover"]').setAttribute('data-test-id', 'katalog.button.default');` }],
  ['katalog: rol tanımdakiyle aynı değil (anahtar düğme oldu)', 'screen=katalog&state=girdiler&theme=dark&lang=tr', 'rol', { js: `document.querySelector('[data-test-id="katalog.toggle.default"]').setAttribute('role', 'button');` }],
  ['sözde dil: düğme dar kaba sığmadı ve kesildi (UI-1.29)', 'screen=katalog&state=dugmeler&theme=dark&lang=pseudo', 'kırpma', { css: '.btn { max-width: 30px !important; overflow: hidden !important; }' }],
  ['katalog: ikon düğmesinin adı silindi', 'screen=katalog&state=dugmeler&theme=dark&lang=tr', 'rol', { js: `const b = document.querySelector('[data-test-id="katalog.icon-button.hover"]'); b.removeAttribute('aria-label'); b.removeAttribute('title');` }],
];

async function pageCase(page, cdp, q, mut) {
  await page.goto(url(q));
  await page.waitForSelector('body[data-ready="1"]');
  if (mut) {
    if (mut.css) await page.addStyleTag({ content: mut.css });
    if (mut.js) await page.evaluate(mut.js);
    await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
  }
  const km = /screen=katalog&state=(\w+)/.exec(q);
  const r = await auditPage(page, cdp, { pixels: true, focus: true, catalogue: km ? { group: km[1] } : null });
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

  // dosya düzeyi (0mf43w): bileşen tanımı (lint), üretimin güncelliği (Rust, CSS, tarayıcı verisi)
  {
    const base = JSON.parse(readFileSync(join(design, 'catalogue', 'components.json'), 'utf8'));
    const mut = fn => { const d = JSON.parse(JSON.stringify(base)); fn(d); return d; };
    const find = (d, id) => d.components.find(c => c.id === id);
    const LINT = [
      ['bileşenin test_id\'si silindi', d => delete find(d, 'toggle').testId],
      ['bileşenin test_id\'si büyük harfli', d => { find(d, 'toggle').testId = 'Toggle'; }],
      ['bileşenin test_id\'si id\'den farklı', d => { find(d, 'toggle').testId = 'switch'; }],
      ['etkileşimli bileşene "na" yazıldı (durum atlandı)', d => { find(d, 'button').na = { pressed: 'gerek yok' }; }],
      ['"na" gerekçesiz', d => { find(d, 'badge').na.hover = ''; }],
      ['durağan metin aria_label ile veriliyor (zna5th)', d => { find(d, 'status-pill').gpui.text = 'label'; }],
      ['başlık rolü, platform tuhaflığı yazılmadan (zna5th)', d => { const c = find(d, 'badge'); c.role = 'heading'; c.gpui = { role: 'Heading', text: 'label' }; }],
      ['bileşenin rolü yok', d => { delete find(d, 'tab').role; }],
      ['etkileşimli bileşenin adı yok', d => { delete find(d, 'tab').name; }],
    ];
    for (const [name, fn] of LINT) rows.push({ name: `bileşen tanımı: ${name}`, kind: 'lint', red: lintComponents(mut(fn)).length > 0, clean: lintComponents(base).length === 0 });
    // üretim: tanım değişti ama Rust/tarayıcı çıktısı yeniden üretilmedi; Rust dosyası elle düzenlendi
    const dir = mkdtempSync(join(tmpdir(), 'k4self-'));
    const j = join(dir, 'components.json');
    writeFileSync(j, JSON.stringify(mut(d => { find(d, 'toggle').role = 'button'; })));
    const run = env => { try { execFileSync(process.execPath, [join(here, 'tokens.mjs'), '--check'], { env: { ...process.env, ...env }, stdio: 'pipe' }); return false; } catch { return true; } };
    rows.push({ name: 'bileşen tanımı değişti, Rust ve tarayıcı çıktısı güncellenmedi', kind: 'üretim', red: run({ FAUSTIAN_COMPONENTS_JSON: j }), clean: !run({}) });
    const rs = join(dir, 'generated.rs');
    writeFileSync(rs, readFileSync(join(design, '..', 'crates', 'faustian-tokens', 'src', 'generated.rs'), 'utf8').replace('0x1d, 0x0b, 0x04', '0x1d, 0x0b, 0x05'));
    rows.push({ name: 'generated.rs elle düzenlendi (belirteçten saptı)', kind: 'üretim', red: run({ FAUSTIAN_TOKENS_RS: rs }), clean: !run({}) });
    const T = JSON.parse(readFileSync(join(design, 'tokens', 'tokens.json'), 'utf8'));
    T.color.dark['err'] = '#ff7a8d';
    const tj = join(dir, 'tokens.json');
    writeFileSync(tj, JSON.stringify(T));
    rows.push({ name: 'belirteç rengi değişti, Rust çıktısı yeniden üretilmedi', kind: 'üretim', red: run({ FAUSTIAN_TOKENS_JSON: tj }), clean: !run({}) });
    rmSync(dir, { recursive: true, force: true });
  }

  // sözde dil (v57vpn, UI-1.29): algoritma Rust'la aynı durumları vermeli; bütçe aşılırsa denetim kırmızı
  {
    const { pseudo } = createRequire(import.meta.url)(join(design, 'i18n', 'pseudo.js'));
    const cases = JSON.parse(readFileSync(join(design, 'i18n', 'pseudo-cases.json'), 'utf8')).cases;
    const wrong = cs => cs.filter(([en, want]) => pseudo(en) !== want).length;
    const bent = cases.map(([en, want], i) => (i === 0 ? [en, want + 'x'] : [en, want]));
    rows.push({ name: 'sözde dil: JavaScript algoritması Rust ile paylaşılan durumlardan saptı', kind: 'sözde dil', red: wrong(bent) > 0, clean: wrong(cases) === 0 });
    // pano: sözde dilde bilinen kırpmaları olan bir ekran (15–23 px, macOS'ta da Linux'ta da); boş listeyle YENİ görünmeli.
    const runKnown = known => { try { execFileSync(process.execPath, [join(here, 'check.mjs'), '--screen', 'pano', '--lang', 'pseudo'], { env: { ...process.env, ...(known === null ? {} : { FAUSTIAN_PSEUDO_KNOWN: known }) }, stdio: 'pipe' }); return false; } catch { return true; } };
    rows.push({ name: 'sözde dil: bilinenler listesinde olmayan YENİ kırpma', kind: 'sözde dil', red: runKnown('[]'), clean: !runKnown(null) });
    // TR/EN ekranları tabanla aynı (B1): bozukluk yalnız ilgili birleşimde görünür; kapsamdaki her birleşim kırmızı vermeli
    const same = (plant, extra = []) => { try { execFileSync(process.execPath, [join(here, 'same-as-base.mjs'), '--base', 'WORKTREE', '--screen', 'pano', ...(plant ? ['--plant-css', plant] : []), ...extra], { stdio: 'pipe', env: process.env }); return false; } catch { return true; } };
    const cleanSame = !same('');
    for (const [name, css] of [
      ['ray satırı 22 → 24 px (her ekran)', '.subs { height: auto !important; min-height: 24px !important; }'],
      ['yalnız koyu·EN', 'html[data-theme="dark"][lang="en"] .btn { margin-left: 2px !important; }'],
      ['yalnız açık·TR', 'html[data-theme="light"][lang="tr"] .btn { margin-left: 2px !important; }'],
      ['yalnız sıcak koyu·TR', 'html[data-theme="dark-warm"] .btn { margin-left: 2px !important; }'],
      ['yalnız %125 büyük yazı', 'html[data-scale="125"] .btn { margin-left: 2px !important; }'],
      ['yalnız sıkı yoğunluk', 'html[data-density="compact"] .btn { margin-left: 2px !important; }'],
    ]) rows.push({ name: `TR/EN ekranı tabandan saptı: ${name}`, kind: 'tabanla aynı', red: same(css), clean: cleanSame });
    // oynak sayfalar: listede olmayan oynaklık kırmızı; listedeyse maskelenir, ama maske içinde olmayan gerçek değişiklik yine kırmızı
    const tmpd = mkdtempSync(join(tmpdir(), 'k4self-'));
    const listed = join(tmpd, 'flaky.json');
    writeFileSync(listed, JSON.stringify({ max: 1000, pages: ['pano/*'] }));
    rows.push({ name: 'oynak sayfa listede yok', kind: 'tabanla aynı', red: same('', ['--plant-base-flaky']), clean: cleanSame });
    const withList = (plant) => { try { execFileSync(process.execPath, [join(here, 'same-as-base.mjs'), '--base', 'WORKTREE', '--screen', 'pano', '--plant-base-flaky', ...(plant ? ['--plant-css', plant] : [])], { stdio: 'pipe', env: { ...process.env, FAUSTIAN_FLAKY_FILE: listed } }); return false; } catch { return true; } };
    rows.push({ name: 'listedeki oynak sayfada gerçek değişiklik (maske dışı)', kind: 'tabanla aynı', red: withList('.btn { margin-left: 2px !important; }'), clean: !withList('') });
    const small = join(tmpd, 'small.json');
    writeFileSync(small, JSON.stringify({ max: 0, pages: JSON.parse(readFileSync(listed, 'utf8')).pages }));
    rows.push({ name: 'oynak sayfa sayısı üst sınırı aştı', kind: 'tabanla aynı', red: (() => { try { execFileSync(process.execPath, [join(here, 'same-as-base.mjs'), '--base', 'WORKTREE', '--screen', 'pano', '--plant-base-flaky'], { stdio: 'pipe', env: { ...process.env, FAUSTIAN_FLAKY_FILE: small } }); return false; } catch { return true; } })(), clean: cleanSame });
    // pseudo-known.json'a tabanda olmayan kayıt eklendi
    const grownFile = join(tmpd, 'known.json');
    writeFileSync(grownFile, JSON.stringify({ entries: [...JSON.parse(readFileSync(join(design, 'i18n', 'pseudo-known.json'), 'utf8')).entries, 'pano/normal|uydurma kayıt|x'] }));
    rows.push({ name: 'pseudo-known.json\'a tabanda olmayan kayıt eklendi', kind: 'sözde dil', red: (() => { try { execFileSync(process.execPath, [join(here, 'same-as-base.mjs'), '--base', 'WORKTREE', '--screen', 'pano', '--quick'], { stdio: 'pipe', env: { ...process.env, FAUSTIAN_KNOWN_FILE: grownFile } }); return false; } catch { return true; } })(), clean: cleanSame });
    // pseudo-known.json: artık görülmeyen (bayat) kayıt
    const staleKnown = JSON.stringify([...JSON.parse(readFileSync(join(design, 'i18n', 'pseudo-known.json'), 'utf8')).entries, 'ajanlar/normal|uydurma bayat kayıt|y']);
    rows.push({ name: 'sözde dil: bilinenler listesinde artık görülmeyen (bayat) kayıt', kind: 'sözde dil', red: (() => { try { execFileSync(process.execPath, [join(here, 'check.mjs'), '--lang', 'pseudo'], { stdio: 'pipe', env: { ...process.env, FAUSTIAN_PSEUDO_KNOWN: staleKnown } }); return false; } catch { return true; } })(), clean: true });
    rmSync(tmpd, { recursive: true, force: true });
  }

  const browser = await chromium.launch({ headless: true });
  const { page, cdp } = await newAuditPage(browser);
  {
    await page.goto(url('screen=pano&state=normal&theme=dark&lang=en'));
    await page.waitForSelector('body[data-ready="1"]');
    const enTranslated = await pseudoTranslated(page);
    await page.goto(url('screen=pano&state=normal&theme=dark&lang=pseudo'));
    await page.waitForSelector('body[data-ready="1"]');
    rows.push({ name: 'sözde dil: sayfa sözde dile çevrilmedi (İngilizce kaldı)', kind: 'sözde dil', red: !enTranslated, clean: await pseudoTranslated(page) });
  }
  const baseline = new Map();
  for (const [name, q, kind, mut] of CASES) {
    if (!baseline.has(q)) baseline.set(q, await pageCase(page, cdp, q, null));
    const before = baseline.get(q).filter(f => f.kind === kind);
    const after = (await pageCase(page, cdp, q, mut)).filter(f => f.kind === kind);
    rows.push({ name, kind, red: after.length > before.length, clean: before.length === 0, sample: after[0] ? after[0].what.slice(0, 110) : '' });
  }
  // 16a8m4: design/shots'ta eski görüntü. Ayarlar'ın dark-warm'ı, nav'a bir satır gelince (#1237) yeniden
  // çekilmemişti; burada o görüntü "MCP istemcileri" satırı silinmiş çizimden, depodakiler gibi kayıplı WebP
  // olarak yapılır. Temiz: bugünkü çizimden yapılan görüntü.
  {
    const shotPage = await open(browser);
    const shoot = async js => {
      await shotPage.goto(url('screen=ayarlar&state=normal&theme=dark-warm&lang=tr'));
      await shotPage.waitForSelector('body[data-ready="1"]');
      if (js) {
        await shotPage.evaluate(js);
        await shotPage.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
      }
      const png = 'data:image/png;base64,' + (await shotPage.screenshot()).toString('base64');
      const webp = await shotPage.evaluate(async src => {
        const i = new Image(); i.src = src; await i.decode();
        const c = new OffscreenCanvas(i.naturalWidth, i.naturalHeight); c.getContext('2d').drawImage(i, 0, 0);
        const b = new Uint8Array(await (await c.convertToBlob({ type: 'image/webp', quality: 0.88 })).arrayBuffer());
        let s = ''; for (let k = 0; k < b.length; k += 0x8000) s += String.fromCharCode(...b.subarray(k, k + 0x8000));
        return btoa(s);
      }, png);
      return Buffer.from(webp, 'base64');
    };
    const tmp = mkdtempSync(join(tmpdir(), 'k4self-shots-'));
    const shotsOf = async (name, js) => {
      const d = join(tmp, name, 'shots', 'ayarlar');
      mkdirSync(d, { recursive: true });
      writeFileSync(join(d, 'normal.dark-warm.tr.webp'), await shoot(js));
      return checkShots(join(tmp, name), { design });
    };
    const old = await shotsOf('eski', `[...document.querySelectorAll('.sx-nav .list-row')].find(e => e.textContent.trim() === 'MCP istemcileri').remove();`);
    const fresh = await shotsOf('taze', null);
    await shotPage.close();
    rmSync(tmp, { recursive: true, force: true });
    rows.push({ name: 'design/shots: ekran değişti, görüntüsü (ayarlar dark-warm) yeniden çekilmedi', kind: 'görüntü', red: old.some(r => /^eski:/.test(r.error || '')), clean: fresh.every(r => !r.error), sample: (old[0] && old[0].error) || '' });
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
