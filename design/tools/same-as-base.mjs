// TR ve EN ekranları tabanla piksel piksel aynı mı (v57vpn, B1). Sahip tasarımı onayladıktan sonra (plan/13, Kapı D-G)
// onaylı görünüm sahibin onayı olmadan değişmez: bu denetim, taban sürümün design/ klasörünü (git) geçici bir yere
// çıkarır, her ekranı her durumda koyu·TR ve açık·EN çizer (aynı makinede, aynı Chromium), tabanla bu sürümü bayt bayt
// karşılaştırır. Onaylı bir değişiklik design/i18n/same-as-base-allow.json'a yazılır (ekran/durum/tema/dil).
// Tabanın kendi iki çizimi birbirinden farklıysa (oynak sayfa) o sayfa atlanır ve sayılır.
// --base WORKTREE: taban olarak çalışma ağacının kendisi (selftest.mjs); --plant-css <css>: bu sürümün çizimlerine CSS ekler (selftest: bozukluk).
// Kullanım: node same-as-base.mjs --base <git ref> [--screen a,b] [--also dark-warm:tr] [--plant-css <css>]
import { chromium } from 'playwright';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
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
const COMBOS = [['dark', 'tr'], ['light', 'en'], ...(arg('also') ? arg('also').split(',').map(x => x.split(':')) : [])];
const allow = new Set(JSON.parse(readFileSync(join(design, 'i18n', 'same-as-base-allow.json'), 'utf8')).pages);

const tmp = mkdtempSync(join(tmpdir(), 'fa-base-'));
try {
  // git archive: yalnız tabanın design/ klasörü; node_modules gerekmez (sayfalar file:// ile açılır)
  mkdirSync(join(tmp, 'base'));
  if (base === 'WORKTREE') execFileSync('cp', ['-R', design, join(tmp, 'base', 'design')]);
  else {
    const tar = execFileSync('git', ['archive', base, 'design'], { cwd: repo, maxBuffer: 1 << 29 });
    execFileSync('tar', ['-x', '-C', join(tmp, 'base')], { input: tar });
  }
  const baseView = join(tmp, 'base', 'design', 'view.html');
  const headView = join(design, 'view.html');
  const u = (view, q) => pathToFileURL(view).href + '?' + q;

  const browser = await chromium.launch({ headless: true });
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1, reducedMotion: 'reduce' });
  const page = await ctx.newPage();
  await page.goto(u(headView, 'screen=__none__'));
  const screens = await page.evaluate(() => Object.values(F.screens).map(s => ({ id: s.id, states: s.states })));
  const plant = arg('plant-css');
  const shot = async (view, q, planted = false) => {
    await page.goto(u(view, q));
    await page.waitForSelector('body[data-ready="1"]');
    if (planted && plant) await page.addStyleTag({ content: plant });
    await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))));
    return page.screenshot();
  };
  let checked = 0, flaky = 0, allowed = 0;
  const diff = [];
  for (const s of screens) {
    if (only && !only.includes(s.id)) continue;
    for (const state of s.states) for (const [theme, lang] of COMBOS) {
      const q = `screen=${s.id}&state=${state}&theme=${theme}&lang=${lang}`;
      const key = `${s.id}/${state}/${theme}/${lang}`;
      const a = await shot(baseView, q);
      const b = await shot(headView, q, true);
      if (a.equals(b)) { checked++; continue; }
      const a2 = await shot(baseView, q);
      if (!a.equals(a2)) { flaky++; continue; }
      if (allow.has(key)) { allowed++; continue; }
      diff.push(key);
    }
  }
  await browser.close();
  for (const k of diff) console.log(`FARKLI ${k}`);
  console.log(JSON.stringify({ base, identical: checked, flaky, allowed, different: diff.length }));
  process.exitCode = diff.length ? 1 : 0;
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
