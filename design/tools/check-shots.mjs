// 16a8m4: design/shots'taki her görüntüyü ekranın bugünkü çizimiyle karşılaştırır. Bu görüntüler elle çekilir
// (shoot.mjs + pack.py). Bir ekran değişip görüntülerinden biri yeniden çekilmezse, örneğin shoot.mjs'in varsayılan
// temaları dark ve light olduğu için elle istenmeyen dark-warm, başka hiçbir denetim bunu görmez: check.mjs
// kuralları, same-as-base tabanın çizimini bugünkü çizimle, check-screenshots yalnız design/screenshots'u denetler.
// Karşılaştırma 4×4 piksellik blokların ortalama rengiyle yapılır. WebP'nin ince çizgide ve renkli küçük yazıda
// bıraktığı kayıp blokta dağılır ve [BLOCK_TOL]'ün altında kalır; yer değiştiren ya da değişen bir yazı kalmaz.
// Ortalaması [BLOCK_TOL]'den fazla ayrılan blok sayısı [MAX_BLOCKS]'u aşan görüntü eskidir.
// Kullanım: node check-shots.mjs [--screen a,b] [--out dir] [--all] [--summary file]
//   --out: eski görüntülerin farkı, PNG (farklı bloklar kırmızı).  --all: her görüntünün farklı blok sayısı.
//   --summary: sonuç Markdown olarak bu dosyaya eklenir (CI'da $GITHUB_STEP_SUMMARY).
// Kırmızıda: eskiyen her görüntü adıyla, yeniden çekme komutu tam olarak ve ekranın dosyasını en son değiştiren commit.
import { chromium } from 'playwright';
import { readdirSync, readFileSync, mkdirSync, writeFileSync, appendFileSync, existsSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { dirname, join } from 'node:path';
import { catalogue, open } from './shoot.mjs';
import { forceStates } from './catalogue.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const arg = (n, d) => { const i = process.argv.indexOf('--' + n); return i > 0 ? process.argv[i + 1] : d; };

/** Bloğun kenarı, piksel. */
export const BLOCK = 4;
/** Bir bloğun ortalama renginde (kanal başına, 0–255) farklı sayılan ayrılık. */
export const BLOCK_TOL = 32;
/** Eski sayılmadan farklı olabilecek blok sayısı. Taze görüntülerde 0 (macOS), ayarlar'ın dark-warm'ı bir nav
 *  satırı eksikken 288 idi. */
export const MAX_BLOCKS = 8;
/** Adı durum.tema.dil.webp olan görüntüler; varyant/ altındaki karşılaştırma görüntüleri değil. */
const NAME = /^([A-Za-z0-9-]+)\.(dark|light|dark-warm|dark-hc|light-hc)\.(tr|en)\.webp$/;

/** `root`/shots'taki görüntüler: [{screen, state, theme, lang, file}]. */
export function shotList(root, only) {
  const dir = join(root, 'shots');
  const out = [];
  for (const screen of readdirSync(dir, { withFileTypes: true }).filter(d => d.isDirectory()).map(d => d.name).sort()) {
    if (screen === 'varyant' || (only && !only.includes(screen))) continue;
    for (const f of readdirSync(join(dir, screen)).sort()) {
      const m = NAME.exec(f);
      if (m) out.push({ screen, state: m[1], theme: m[2], lang: m[3], file: join(dir, screen, f) });
    }
  }
  return out;
}

/** Kayıtlı görüntü (`shot`) ile bugünkü çizim (`now`), ikisi de data URL, tarayıcıda çözülür:
 *  {size?} boyutlar farklıysa; yoksa {blocks, box, diff?}. */
async function compare(page, shot, now, withDiff) {
  return page.evaluate(async ([a, b, B, tol, withDiff]) => {
    const load = src => new Promise((ok, no) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => no(new Error('görüntü okunamadı')); i.src = src; });
    const [A, N] = await Promise.all([load(a), load(b)]);
    const w = N.naturalWidth, h = N.naturalHeight;
    if (A.naturalWidth !== w || A.naturalHeight !== h) return { size: [A.naturalWidth, A.naturalHeight, w, h] };
    const px = img => { const c = new OffscreenCanvas(w, h); const x = c.getContext('2d'); x.drawImage(img, 0, 0); return x.getImageData(0, 0, w, h).data; };
    const p = px(A), q = px(N);
    const bw = Math.floor(w / B), bh = Math.floor(h / B);
    const mean = d => {
      const m = new Float32Array(bw * bh * 3);
      for (let y = 0; y < bh * B; y++) for (let x = 0; x < bw * B; x++) {
        const i = (y * w + x) * 4, j = (((y / B) | 0) * bw + ((x / B) | 0)) * 3;
        m[j] += d[i]; m[j + 1] += d[i + 1]; m[j + 2] += d[i + 2];
      }
      return m;
    };
    const mp = mean(p), mq = mean(q), lim = tol * B * B;
    const bad = new Uint8Array(bw * bh);
    let n = 0, x0 = bw, y0 = bh, x1 = -1, y1 = -1;
    for (let k = 0; k < bw * bh; k++) {
      const j = k * 3;
      if (Math.max(Math.abs(mp[j] - mq[j]), Math.abs(mp[j + 1] - mq[j + 1]), Math.abs(mp[j + 2] - mq[j + 2])) <= lim) continue;
      bad[k] = 1; n++;
      const x = k % bw, y = (k - x) / bw;
      x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y);
    }
    let diff = null;
    if (withDiff && n) {
      const out = new ImageData(w, h);
      for (let i = 0; i < q.length; i += 4) {
        const k = i / 4, x = k % w, y = (k - x) / w, blk = bad[((y / B) | 0) * bw + ((x / B) | 0)];
        const g = (q[i] + q[i + 1] + q[i + 2]) / 12;
        out.data[i] = blk ? 255 : g; out.data[i + 1] = blk ? 0 : g; out.data[i + 2] = blk ? 0 : g; out.data[i + 3] = 255;
      }
      const c = new OffscreenCanvas(w, h); c.getContext('2d').putImageData(out, 0, 0);
      const bl = await c.convertToBlob({ type: 'image/png' });
      diff = await new Promise(ok => { const f = new FileReader(); f.onload = () => ok(f.result); f.readAsDataURL(bl); });
    }
    return { blocks: n, box: n ? [x0 * B, y0 * B, (x1 + 1) * B, (y1 + 1) * B] : null, diff };
  }, [shot, now, BLOCK, BLOCK_TOL, withDiff]);
}

/** `root`/shots'taki her görüntü, `design`'ın bugünkü çizimiyle: [{name, blocks, error?}]. */
export async function checkShots(root, { only, out, design = root } = {}) {
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await open(browser);
    const cdp = await page.context().newCDPSession(page);
    const cat = await catalogue(page);
    const cmp = await browser.newPage();
    const results = [];
    for (const s of shotList(root, only)) {
      const def = cat.find(c => c.id === s.screen);
      const name = `${s.screen}/${s.state}.${s.theme}.${s.lang}`;
      if (!def || !def.states.includes(s.state)) {
        results.push({ name, error: `${def ? 'ekranda bu durum' : 'bu ekran'} yok; görüntüyü sil` });
        continue;
      }
      await page.goto(pathToFileURL(join(design, 'view.html')).href + `?screen=${s.screen}&state=${s.state}&theme=${s.theme}&lang=${s.lang}`);
      await page.waitForSelector('body[data-ready="1"]');
      if (s.screen === 'katalog') await forceStates(page, cdp);
      const now = 'data:image/png;base64,' + (await page.screenshot()).toString('base64');
      const shot = 'data:image/webp;base64,' + readFileSync(s.file).toString('base64');
      const r = await compare(cmp, shot, now, !!out);
      if (r.size) { results.push({ name, error: `boyutu ${r.size[0]}×${r.size[1]}, bugünkü çizim ${r.size[2]}×${r.size[3]}` }); continue; }
      const res = { name, blocks: r.blocks };
      if (r.blocks > MAX_BLOCKS) {
        res.error = `eski: ${r.blocks} blok (${BLOCK}×${BLOCK}) bugünkü çizimden farklı (sınır ${MAX_BLOCKS}), bölge x ${r.box[0]}–${r.box[2]}, y ${r.box[1]}–${r.box[3]}`;
        if (r.diff) {
          mkdirSync(join(out, s.screen), { recursive: true });
          writeFileSync(join(out, s.screen, `${s.state}.${s.theme}.${s.lang}.fark.png`), Buffer.from(r.diff.split(',')[1], 'base64'));
        }
      }
      results.push(res);
    }
    return results;
  } finally {
    await browser.close();
  }
}

/** Eskiyen görüntülerin yeniden çekilme komutu, depo kökünden: ekran başına bir shoot.mjs (durum, tema, dil). */
export function regenCommand(names) {
  const by = new Map();
  for (const n of names) {
    const [screen, rest] = n.split('/');
    const [state, theme, lang] = rest.split('.');
    const k = `${screen} ${theme} ${lang}`;
    if (!by.has(k)) by.set(k, { screen, theme, lang, states: [] });
    by.get(k).states.push(state);
  }
  const shots = [...by.values()].map(g => `node shoot.mjs --screen ${g.screen} --state ${g.states.join(',')} --theme ${g.theme} --lang ${g.lang}`);
  return `cd design/tools && rm -rf ../shots-raw && ${shots.join(' && ')} && python3 pack.py`;
}

/** Ekranın dosyasını en son değiştiren commit ("kısa-sha başlık", başlıkta PR numarası); git yoksa ya da dosya yoksa null. */
function lastChange(screen) {
  const f = join(here, '..', 'app', 'screens', `${screen}.js`);
  if (!existsSync(f)) return null;
  try {
    return execFileSync('git', ['log', '-1', '--format=%h %s', '--', f], { cwd: here, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim() || null;
  } catch { return null; }
}

async function main() {
  const only = arg('screen') ? arg('screen').split(',') : null;
  const results = await checkShots(join(here, '..'), { only, out: arg('out') });
  const bad = results.filter(r => r.error);
  if (process.argv.includes('--all')) for (const r of results) console.log(`${r.blocks ?? '-'}\t${r.name}`);
  const most = Math.max(0, ...results.filter(r => !r.error).map(r => r.blocks));
  const head = `${results.length} görüntü bugünkü çizimle karşılaştırıldı, ${bad.length} hata; eski olmayanlarda en çok ${most} farklı blok`;
  const lines = [];
  for (const r of bad) console.log(`HATA ${r.name}: ${r.error}`);
  console.log(head);
  const stale = bad.filter(r => /^eski:/.test(r.error)).map(r => r.name);
  if (stale.length) {
    const cmd = regenCommand(stale);
    console.log(`Yeniden çek (depo kökünden, macOS'ta) ve commit et:\n  ${cmd}`);
    const screens = [...new Set(stale.map(n => n.split('/')[0]))];
    for (const sc of screens) { const c = lastChange(sc); if (c) console.log(`${sc}: ekranın dosyasını en son değiştiren ${c}`); }
    lines.push('### design/shots: eskiyen görüntüler', '', ...bad.map(r => `- \`${r.name}\`: ${r.error}`), '',
      'Yeniden çek (depo kökünden, macOS\'ta) ve commit et:', '', '```sh', cmd, '```', '',
      ...screens.map(sc => [sc, lastChange(sc)]).filter(([, c]) => c).map(([sc, c]) => `- ${sc}: ekranın dosyasını en son değiştiren ${c}`));
  } else if (bad.length) {
    lines.push('### design/shots', '', ...bad.map(r => `- \`${r.name}\`: ${r.error}`));
  } else {
    lines.push('### design/shots', '', head);
  }
  if (arg('summary')) appendFileSync(arg('summary'), lines.join('\n') + '\n');
  process.exit(bad.length ? 1 : 0);
}
if (import.meta.url === pathToFileURL(process.argv[1]).href) main().catch(e => { console.error(e); process.exit(1); });
