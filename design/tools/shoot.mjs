// Ekranları görünmez Chromium'da çizer (pencere açılmaz, öne gelmez) ve PNG olarak kaydeder.
// Kullanım: node shoot.mjs [--screen a,b] [--state normal,bos] [--theme dark,light] [--lang tr,en]
//                          [--out dir] [--extra "density=compact&scale=125"] [--name suffix]
// Çıktı: <out>/<ekran>/<durum>.<tema>.<dil>[.<ad>].png  (varsayılan out: design/shots-raw, git dışı)
import { chromium } from 'playwright';
import { mkdirSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { forceStates } from './catalogue.mjs';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const design = join(here, '..');
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i > 0 ? process.argv[i + 1] : d; };
const list = (n, d) => (arg(n) ? arg(n).split(',') : d);

export async function catalogue(page) {
  await page.goto(pathToFileURL(join(design, 'view.html')).href + '?screen=__none__');
  return page.evaluate(() => Object.values(F.screens).map(s => ({ id: s.id, no: s.no, title: s.title, states: s.states, extra: s.extra || {}, hidden: !!s.hidden })));
}

export async function open(browser) {
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1, reducedMotion: 'reduce' });
  return ctx.newPage();
}

export function url(q) { return pathToFileURL(join(design, 'view.html')).href + '?' + q; }

async function main() {
  const browser = await chromium.launch({ headless: true });
  const page = await open(browser);
  const cdp = await page.context().newCDPSession(page);
  const cat = await catalogue(page);
  const screens = list('screen', cat.map(s => s.id));
  const themes = list('theme', ['dark', 'light']);
  const langs = list('lang', ['tr', 'en']);
  const out = arg('out', join(design, 'shots-raw'));
  const extra = arg('extra', '');
  const name = arg('name', '');
  let n = 0;
  for (const id of screens) {
    const def = cat.find(s => s.id === id);
    if (!def) { console.error('ekran yok:', id); continue; }
    const states = list('state', def.states).filter(s => def.states.includes(s));
    mkdirSync(join(out, id), { recursive: true });
    for (const state of states) for (const theme of themes) for (const lang of langs) {
      await page.goto(url(`screen=${id}&state=${state}&theme=${theme}&lang=${lang}${extra ? '&' + extra : ''}`));
      await page.waitForSelector('body[data-ready="1"]');
      if (id === 'katalog') await forceStates(page, cdp); // üzerinde, basılı, odak: gerçek CSS durumları
      const file = join(out, id, `${state}.${theme}.${lang}${name ? '.' + name : ''}.png`);
      await page.screenshot({ path: file });
      n++;
    }
  }
  await browser.close();
  console.log(`${n} görüntü → ${out}`);
}
if (import.meta.url === pathToFileURL(process.argv[1]).href) main().catch(e => { console.error(e); process.exit(1); });
