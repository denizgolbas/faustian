// TR ve EN ekranları tabanla piksel piksel aynı mı (v57vpn, B1). Sahip tasarımı onayladıktan sonra (plan/13, Kapı D-G)
// onaylı görünüm sahibin onayı olmadan değişmez: bu denetim, taban sürümün design/ klasörünü (git) geçici bir yere
// çıkarır ve her ekranı her durumda, aynı makinede ve aynı Chromium'da, tabanla bu sürümden çizip bayt bayt karşılaştırır.
// Kapsam (varsayılan): koyu·TR, koyu·EN, açık·TR, açık·EN, sıcak·TR; ayrıca koyu·TR üzerinde scale=125 (büyük yazı),
// density=compact (sıkı yoğunluk) ve rail=right (ray sağda). --quick: yalnız koyu·TR ve açık·EN (yerel hız için).
// Onaylı bir değişiklik design/i18n/same-as-base-allow.json'a yazılır (ekran/durum/tema/dil[/ek]).
// Oynak sayfalar (tabanın kendi iki çizimi farklı): adıyla design/i18n/same-as-base-flaky.json'da listelenir (`ekran/*` bir ekranın tamamı); listede olmayan
// oynaklık ve listenin üst sınırını aşan sayı kırmızıdır; listedeki sayfa atlanmaz: tabanın iki çizimi arasında değişen
// pikseller maskelenir, geri kalanı sıfır farkla karşılaştırılır.
// --base WORKTREE: taban olarak çalışma ağacının kendisi (selftest.mjs); --plant-css <css>: bu sürümün çizimlerine CSS ekler (selftest).
// Ek denetim: design/i18n/pseudo-known.json'a tabanda olmayan kayıt eklenmişse (ve izinli değilse) kırmızı.
// Kullanım: node same-as-base.mjs --base <git ref> [--screen a,b] [--quick] [--plant-css <css>]
import { chromium } from 'playwright';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const design = join(here, '..');
const repo = join(design, '..');
const arg = n => { const i = process.argv.indexOf('--' + n); return i > 0 ? process.argv[i + 1] : undefined; };

const base = arg('base');
if (!base) { console.error('kullanım: node same-as-base.mjs --base <git ref>'); process.exit(2); }
const only = arg('screen') ? arg('screen').split(',') : null;
const quick = process.argv.includes('--quick');
// [tema, dil, ek sorgu]
const COMBOS = quick
  ? [['dark', 'tr', ''], ['light', 'en', '']]
  : [['dark', 'tr', ''], ['dark', 'en', ''], ['light', 'tr', ''], ['light', 'en', ''], ['dark-warm', 'tr', ''], ['dark', 'tr', 'scale=125'], ['dark', 'tr', 'density=compact'], ['dark', 'tr', 'rail=right']];
const json = f => JSON.parse(readFileSync(join(design, 'i18n', f), 'utf8'));
const allowDoc = json('same-as-base-allow.json');
const allow = new Set(allowDoc.pages);
// selftest: FAUSTIAN_FLAKY_FILE / FAUSTIAN_KNOWN_FILE ile başka liste; --plant-base-flaky: tabanın çizimlerine her seferinde başka yerde bir nokta koyar (oynaklık taklidi)
const flakyDoc = process.env.FAUSTIAN_FLAKY_FILE ? JSON.parse(readFileSync(process.env.FAUSTIAN_FLAKY_FILE, 'utf8')) : json('same-as-base-flaky.json');
const flakyListed = new Set(flakyDoc.pages);

const tmp = mkdtempSync(join(tmpdir(), 'fa-base-'));
try {
  mkdirSync(join(tmp, 'base'));
  if (base === 'WORKTREE') execFileSync('cp', ['-R', design, join(tmp, 'base', 'design')]);
  else {
    const tar = execFileSync('git', ['archive', base, 'design'], { cwd: repo, maxBuffer: 1 << 29 });
    execFileSync('tar', ['-x', '-C', join(tmp, 'base')], { input: tar });
  }
  const baseView = join(tmp, 'base', 'design', 'view.html');
  const headView = join(design, 'view.html');
  const u = (view, q) => pathToFileURL(view).href + '?' + q;

  // --disable-partial-raster: Chromium bir bölgeyi ilk çizdikten sonra yeniden boyarsa yalnız değişen dikdörtgeni yeniden çizer;
  // o dikdörtgenin içinden geçen yuvarlak bir kenarın yumuşatması birkaç pikselde farklı çıkar (ayarlar/limitler'deki sayı kutusu).
  // Yeniden boyamanın ilk çizimden önce mi sonra mı geldiği zamanlamaya bağlı olduğundan aynı sayfa iki ayrı görüntü veriyordu.
  // Bayrakla her çizim karoyu baştan çizer: görüntü zamanlamadan bağımsız olur. Karşılaştırma kuralı değişmez (bayt eşitliği).
  const browser = await chromium.launch({ headless: true, args: ['--disable-partial-raster'] });
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1, reducedMotion: 'reduce' });
  const page = await ctx.newPage();
  await page.goto(u(headView, 'screen=__none__'));
  const screens = await page.evaluate(() => Object.values(F.screens).map(s => ({ id: s.id, states: s.states })));
  // Tabanda olmayan ekran (bu sürümde eklenen) karşılaştırılmaz: tabanı yok. Adıyla yazılır.
  await page.goto(u(baseView, 'screen=__none__'));
  const inBase = new Set(await page.evaluate(() => Object.keys(F.screens)));
  const added = screens.filter(s => !inBase.has(s.id)).map(s => s.id);
  const plant = arg('plant-css');
  const plantFlaky = process.argv.includes('--plant-base-flaky');
  const shot = async (view, q, planted = false) => {
    await page.goto(u(view, q));
    await page.waitForSelector('body[data-ready="1"]');
    if (planted && plant) await page.addStyleTag({ content: plant });
    if (plantFlaky && view === baseView) await page.addStyleTag({ content: `body::after{content:"";position:fixed;left:${(Math.random() * 1000) | 0}px;top:${(Math.random() * 600) | 0}px;width:4px;height:4px;background:#f0f;z-index:99999}` });
    // yazı tipleri yüklensin, ardından kısa bir bekleme: oynaklığın başlıca kaynakları (geç yüklenen yazı tipi, imleç, animasyon) kapanır
    await page.evaluate(() => document.fonts.ready);
    await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(r, 150)))));
    return page.screenshot({ animations: 'disabled', caret: 'hide' });
  };
  // iki PNG'nin farklı pikselleri (tarayıcıda çözülür): { n, idx } — idx: farklı piksellerin sırası (çok farklıysa null)
  const pixelDiff = (a, b) => page.evaluate(async ([x, y]) => {
    const dec = async s => { const img = new Image(); img.src = 'data:image/png;base64,' + s; await img.decode(); const c = document.createElement('canvas'); c.width = img.width; c.height = img.height; const g = c.getContext('2d'); g.drawImage(img, 0, 0); return g.getImageData(0, 0, c.width, c.height); };
    const [p, q] = [await dec(x), await dec(y)];
    if (p.width !== q.width || p.height !== q.height) return { n: -1, idx: null };
    const idx = []; let n = 0;
    const len = p.width * p.height;
    for (let i = 0; i < len; i++) { const j = i * 4; if (p.data[j] !== q.data[j] || p.data[j + 1] !== q.data[j + 1] || p.data[j + 2] !== q.data[j + 2]) { n++; if (n <= 200000) idx.push(i); } }
    return { n, idx: n <= 200000 ? idx : null };
  }, [a.toString('base64'), b.toString('base64')]);
  let checked = 0, allowed = 0, maskedOk = 0;
  const diff = [], flakyFound = [], flakyBad = [];
  for (const s of screens) {
    if (only && !only.includes(s.id)) continue;
    if (!inBase.has(s.id)) continue;
    for (const state of s.states) for (const [theme, lang, extra] of COMBOS) {
      const q = `screen=${s.id}&state=${state}&theme=${theme}&lang=${lang}${extra ? '&' + extra : ''}`;
      const key = `${s.id}/${state}/${theme}/${lang}${extra ? '/' + extra : ''}`;
      const a = await shot(baseView, q);
      const b = await shot(headView, q, true);
      if (a.equals(b)) { checked++; continue; }
      const a2 = await shot(baseView, q);
      if (!a.equals(a2)) {
        // oynak sayfa
        flakyFound.push(key);
        if (!flakyListed.has(key) && !flakyListed.has(key.split('/')[0] + '/*')) { flakyBad.push(key); continue; }
        const m = await pixelDiff(a, a2);
        const d = await pixelDiff(a, b);
        const mask = new Set(m.idx || []);
        const outside = (d.idx || []).filter(i => !mask.has(i)).length;
        if (d.n < 0 || d.idx === null || outside > 0) diff.push(key);
        else maskedOk++;
        continue;
      }
      if (allow.has(key)) { allowed++; continue; }
      diff.push(key);
    }
  }
  await browser.close();

  // pseudo-known.json yalnız kısalır: tabanda olmayan kayıt (izinli değilse) kırmızı
  const grown = [];
  let baseKnown = null;
  const bk = join(tmp, 'base', 'design', 'i18n', 'pseudo-known.json');
  if (existsSync(bk)) baseKnown = new Set(JSON.parse(readFileSync(bk, 'utf8')).entries);
  if (baseKnown) for (const e of (process.env.FAUSTIAN_KNOWN_FILE ? JSON.parse(readFileSync(process.env.FAUSTIAN_KNOWN_FILE, 'utf8')) : json('pseudo-known.json')).entries) if (!baseKnown.has(e) && !(allowDoc.pseudoKnown || []).includes(e)) grown.push(e);

  for (const k of diff) console.log(`FARKLI ${k}`);
  for (const k of flakyBad) console.log(`OYNAK (listede yok) ${k}`);
  for (const k of grown) console.log(`BİLİNENLERE EKLENMİŞ (tabanda yok, izinli değil) ${k}`);
  if (flakyFound.length > flakyDoc.max) console.log(`oynak sayfa sayısı ${flakyFound.length} > üst sınır ${flakyDoc.max}`);
  console.log(`oynak sayfalar (${flakyFound.length}): ${flakyFound.join(', ') || '—'}`);
  console.log(`tabanda olmayan yeni ekranlar (karşılaştırılmadı): ${added.join(', ') || '—'}`);
  console.log(JSON.stringify({ base, identical: checked, flaky: flakyFound.length, flakyMaskedOk: maskedOk, allowed, different: diff.length, flakyNotListed: flakyBad.length, pseudoKnownGrown: grown.length }));
  process.exitCode = diff.length || flakyBad.length || grown.length || flakyFound.length > flakyDoc.max ? 1 : 0;
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
