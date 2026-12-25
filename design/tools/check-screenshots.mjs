// cbs19b: beta ekran görüntülerinin denetimi. Kırmızı olur: listedeki bir ekranın görüntüsü yoksa, bir görüntü 2560 px'ten dardır,
// bir ad ekran listesiyle (ekran.tema.dil.os.webp) eşleşmez ya da listede olmayan/fazla dosya vardır.
// Ekran listesi design/screenshots.txt (kimlikler tasarım kataloğunda olmalı).  Kullanım: node check-screenshots.mjs [--selftest]
// --selftest: geçici bir kopyada bilerek bozukluk eklenir; her birinde denetimin kırmızı vermesi gerekir.
import { chromium } from 'playwright';
import { readdirSync, readFileSync, mkdtempSync, cpSync, rmSync, renameSync, copyFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { dirname, join } from 'node:path';
import { open } from './shoot.mjs';
import { OSES, COMBOS, screenIds } from './frame.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const design = join(here, '..');
export const MIN_WIDTH = 2560;

/** WebP genişliği (VP8, VP8L, VP8X); okunamazsa null. */
export function webpWidth(buf) {
  if (buf.length < 30 || buf.toString('ascii', 0, 4) !== 'RIFF' || buf.toString('ascii', 8, 12) !== 'WEBP') return null;
  const k = buf.toString('ascii', 12, 16);
  if (k === 'VP8 ') return buf.readUInt16LE(26) & 0x3fff;
  if (k === 'VP8L') return (buf.readUInt32LE(21) & 0x3fff) + 1;
  if (k === 'VP8X') return buf.readUIntLE(24, 3) + 1;
  return null;
}

export function expectedNames(screens) {
  const out = [];
  for (const s of screens) for (const [theme, lang] of COMBOS) for (const os of OSES) out.push(`${s}.${theme}.${lang}.${os}.webp`);
  return out;
}

/** dir içindeki görüntüleri ekran listesine göre denetler; hata metinleri döner. */
export function checkDir(dir, screens) {
  const errs = [];
  const want = new Set(expectedNames(screens));
  const have = readdirSync(dir).filter(f => !f.startsWith('.'));
  for (const w of want) if (!have.includes(w)) errs.push(`görüntü yok: ${w}`);
  for (const f of have) {
    if (!want.has(f)) { errs.push(`ad ekran listesiyle eşleşmiyor: ${f}`); continue; }
    const w = webpWidth(readFileSync(join(dir, f)));
    if (w === null) errs.push(`WebP okunamadı: ${f}`);
    else if (w < MIN_WIDTH) errs.push(`çok dar (${w} < ${MIN_WIDTH}): ${f}`);
  }
  return errs;
}

async function screenList() {
  const b = await chromium.launch({ headless: true });
  try { return await screenIds(await open(b)); } finally { await b.close(); }
}

async function main() {
  const screens = await screenList();
  const dir = join(design, 'screenshots');
  const errs = checkDir(dir, screens);
  if (process.argv.includes('--selftest')) return selftest(dir, screens, errs);
  errs.forEach(e => console.error('✗ ' + e));
  console.log(`${expectedNames(screens).length} görüntü beklendi, ${errs.length} hata`);
  process.exit(errs.length ? 1 : 0);
}

function selftest(dir, screens, base) {
  if (base.length) { console.error('selftest: bozulmamış küme zaten kırmızı:\n' + base.join('\n')); process.exit(1); }
  const narrow = join(design, 'shots', 'pano', 'normal.dark.tr.webp'); // 1440 px'lik gerçek bir WebP
  const first = expectedNames(screens)[0];
  const cases = [
    ['ekranın görüntüsü silindi', t => rmSync(join(t, first)), /görüntü yok/],
    ['görüntü 2560 px\'ten dar', t => copyFileSync(narrow, join(t, first)), /çok dar/],
    ['ad ekran listesiyle eşleşmiyor (yanlış ekran adı)', t => renameSync(join(t, first), join(t, 'yok-ekran.dark.tr.mac.webp')), /eşleşmiyor/],
    ['ad ekran listesiyle eşleşmiyor (tema/dil sırası)', t => renameSync(join(t, first), join(t, first.replace('dark.tr', 'tr.dark'))), /eşleşmiyor/],
    ['bozuk dosya', t => writeFileSync(join(t, first), 'RIFF'), /okunamadı/],
  ];
  let bad = 0;
  for (const [name, mutate, re] of cases) {
    const t = mkdtempSync(join(tmpdir(), 'cbs19b-'));
    try {
      cpSync(dir, t, { recursive: true });
      mutate(t);
      const e = checkDir(t, screens);
      const ok = e.some(x => re.test(x));
      console.log(`${ok ? 'kırmızı (beklenen)' : 'YEŞİL KALDI'}: ${name}`);
      if (!ok) bad++;
    } finally { rmSync(t, { recursive: true, force: true }); }
  }
  process.exit(bad ? 1 : 0);
}
if (import.meta.url === pathToFileURL(process.argv[1]).href) main().catch(e => { console.error(e); process.exit(1); });
