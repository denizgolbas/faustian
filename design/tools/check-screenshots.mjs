// cbs19b: beta ekran görüntülerinin denetimi. Kırmızı olur:
//  - ekran listesi (design/screenshots.txt) boş, ya da tasarım kataloğundaki bir ekran ne listede ne "-id" ile dışarıda
//  - listedeki bir ekranın görüntüsü yok, ad ekran.tema.dil.os.webp ile eşleşmiyor ya da fazladan dosya var
//  - bir görüntü 2560 px'ten dar, WebP okunamıyor ya da boyutlar birbirinden farklı (ince şerit vb.)
//  - görüntüler eski: tasarım girdilerinin özeti INPUT.sha256 ile uyuşmuyor (tek komut: node design/tools/regen-screenshots.mjs)
// Kullanım: node check-screenshots.mjs [--root design/] [--selftest]
// --selftest: geçici bir kopyada bilerek bozukluk eklenir (ve komut satırının çıkış kodu sınanır); her birinde kırmızı beklenir.
import { chromium } from 'playwright';
import { readdirSync, readFileSync, existsSync, mkdtempSync, cpSync, rmSync, renameSync, copyFileSync, writeFileSync, mkdirSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { spawnSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { dirname, join } from 'node:path';
import { open, catalogue } from './shoot.mjs';
import { OSES, COMBOS, readList, preparePage, checkFonts, ALLOWED_FAMILIES } from './frame.mjs';
import { inputHash, inputFiles, pageAssets, STAMP, REGEN } from './screenshot-inputs.mjs';
import { RULES, checkKlavyeExamples } from './keymap-os.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const design = join(here, '..');
export const MIN_WIDTH = 2560;

/** WebP genişlik ve yükseklik (VP8, VP8L, VP8X); okunamazsa null. */
export function webpSize(buf) {
  if (buf.length < 30 || buf.toString('ascii', 0, 4) !== 'RIFF' || buf.toString('ascii', 8, 12) !== 'WEBP') return null;
  const k = buf.toString('ascii', 12, 16);
  if (k === 'VP8 ') return { w: buf.readUInt16LE(26) & 0x3fff, h: buf.readUInt16LE(28) & 0x3fff };
  if (k === 'VP8L') { const d = buf.readUInt32LE(21); return { w: (d & 0x3fff) + 1, h: ((d >>> 14) & 0x3fff) + 1 }; }
  if (k === 'VP8X') return { w: buf.readUIntLE(24, 3) + 1, h: buf.readUIntLE(27, 3) + 1 };
  return null;
}

export function expectedNames(screens) {
  const out = [];
  for (const s of screens) for (const [theme, lang] of COMBOS) for (const os of OSES) out.push(`${s}.${theme}.${lang}.${os}.webp`);
  return out;
}

/** Hepsi birden: liste, görüntüler, boyutlar, damga. root: design klasörü; catIds: tasarım kataloğundaki ekranlar. Hata metinleri döner. */
export function checkAll(root, catIds) {
  const errs = [];
  const listFile = join(root, 'screenshots.txt');
  if (!existsSync(listFile)) return [`ekran listesi yok: screenshots.txt`];
  const { include, exclude } = readList(listFile);
  if (!include.length) errs.push('ekran listesi boş: screenshots.txt\'te en az bir ekran olmalı');
  const cat = new Set(catIds);
  for (const id of [...include, ...exclude]) if (!cat.has(id)) errs.push(`listedeki ekran tasarım kataloğunda yok: ${id}`);
  for (const id of include) if (exclude.includes(id)) errs.push(`ekran hem listede hem dışarıda: ${id}`);
  for (const id of catIds) if (!include.includes(id) && !exclude.includes(id)) errs.push(`ekran için karar yok: ${id} (screenshots.txt'e "${id}" ya da bilerek dışarıda "-${id}" ekle)`);

  const dir = join(root, 'screenshots');
  const want = new Set(expectedNames(include));
  const have = existsSync(dir) ? readdirSync(dir).filter(f => !f.startsWith('.') && f !== STAMP) : [];
  for (const w of want) if (!have.includes(w)) errs.push(`görüntü yok: ${w}`);
  const dims = new Map();
  for (const f of have) {
    if (!want.has(f)) { errs.push(`ad ekran listesiyle eşleşmiyor: ${f}`); continue; }
    const full = join(dir, f);
    if (!statSync(full).isFile()) { errs.push(`dosya değil: ${f}`); continue; }
    const sz = webpSize(readFileSync(full));
    if (!sz) { errs.push(`WebP okunamadı: ${f}`); continue; }
    if (sz.w < MIN_WIDTH) errs.push(`çok dar (${sz.w} < ${MIN_WIDTH}): ${f}`);
    dims.set(f, `${sz.w}x${sz.h}`);
  }
  const sizes = new Set(dims.values());
  if (sizes.size > 1) errs.push(`görüntü boyutları birbirinden farklı (${[...sizes].join(', ')}); farklı olanlar: ${[...dims].filter(([, v]) => v !== [...sizes][0]).map(([f]) => f).join(', ')}`);

  // eski görüntü: girdilerin özeti damgayla aynı olmalı
  if (include.length) {
    const stampFile = join(dir, STAMP);
    const cur = inputHash(root, include);
    const old = existsSync(stampFile) ? readFileSync(stampFile, 'utf8').trim() : null;
    if (old !== cur) errs.push(`görüntüler tasarımın güncel girdileriyle üretilmemiş (${old ? 'özet farklı' : STAMP + ' yok'}); yeniden üret: ${REGEN}`);
  }
  return errs;
}

async function catalogueIds() {
  const b = await chromium.launch({ headless: true });
  try { return (await catalogue(await open(b))).filter(s => !s.hidden).map(s => s.id); } finally { await b.close(); }
}

async function main() {
  const i = process.argv.indexOf('--root');
  const root = i > 0 ? process.argv[i + 1] : design;
  const cat = await catalogueIds();
  const errs = checkAll(root, cat);
  if (process.argv.includes('--selftest')) return selftest(root, cat, errs);
  errs.forEach(e => console.error('✗ ' + e));
  console.log(`${expectedNames(readList(join(root, 'screenshots.txt')).include).length} görüntü beklendi, ${errs.length} hata`);
  process.exit(errs.length ? 1 : 0);
}

// Başlığı geçerli, gövdesi boş WebP (yalnız genişlik/yükseklik okunur): sınır değerleri ve kodlama türleri için.
export function synth(kind, w, h) {
  const b = Buffer.alloc(64);
  b.write('RIFF', 0, 'ascii'); b.writeUInt32LE(56, 4); b.write('WEBP', 8, 'ascii');
  if (kind === 'VP8') { b.write('VP8 ', 12, 'ascii'); b.writeUInt16LE(w, 26); b.writeUInt16LE(h, 28); }
  if (kind === 'VP8L') { b.write('VP8L', 12, 'ascii'); b[20] = 0x2f; b.writeUInt32LE(((w - 1) & 0x3fff) | (((h - 1) & 0x3fff) << 14), 21); }
  if (kind === 'VP8X') { b.write('VP8X', 12, 'ascii'); b.writeUIntLE(w - 1, 24, 3); b.writeUIntLE(h - 1, 27, 3); }
  return b;
}

async function selftest(root, cat, base) {
  if (base.length) { console.error('selftest: bozulmamış küme zaten kırmızı:\n' + base.join('\n')); process.exit(1); }
  let bad = 0;
  const report = (ok, name) => { console.log(`${ok ? 'kırmızı (beklenen)' : 'YEŞİL KALDI'}: ${name}`); if (!ok) bad++; };
  const { include } = readList(join(root, 'screenshots.txt'));
  const names = expectedNames(include);
  const first = names[0];

  // 1) WebP başlık çözümü: kesin değerler (her kodlama türü, sınırın iki yanı)
  for (const kind of ['VP8', 'VP8L', 'VP8X']) for (const w of [2559, 2560, 2604]) {
    const s = webpSize(synth(kind, w, 1659));
    if (!s || s.w !== w || s.h !== 1659) { console.log(`YANLIŞ ÇÖZÜM: ${kind} ${w}`); bad++; }
  }
  // 2) KLAVYE.md örnek çiftleri kurallarla aynı; kurallar bozulunca kırmızı
  if (checkKlavyeExamples().length) { console.log('KLAVYE.md örnekleri kurallarla uyuşmuyor:\n' + checkKlavyeExamples().join('\n')); bad++; }
  report(checkKlavyeExamples(RULES.map(r => r.row.startsWith('⌥⌘ +') ? { ...r, win: ['Ctrl', 'Alt'] } : r)).length > 0, 'tuş kuralı bozuldu (⌥⌘ → Ctrl+Alt)');
  report(checkKlavyeExamples(RULES.filter(r => !r.row.startsWith('⌃⌘ + rakam'))).length > 0, 'tuş kuralı eksik (⌃⌘ + rakam)');
  report(checkKlavyeExamples(RULES.filter(r => !r.row.startsWith('⌥⌘J'))).length > 0, 'tuş kuralı eksik (⌥⌘J → Ctrl+Alt+J istisnası)');
  report(checkKlavyeExamples(RULES.map(r => r.row.startsWith('⌥⌘J') ? { ...r, win: ['Alt', 'Shift'] } : r)).length > 0, 'tuş kuralı bozuldu (⌥⌘J istisnası Alt+Shift)');
  report(checkKlavyeExamples(RULES.map(r => r.row.startsWith('⌃⌘ + ok') ? { ...r, win: ['Ctrl', 'Shift'] } : r)).length > 0, 'tuş kuralı bozuldu (⌃⌘ + ok → Ctrl+Shift)');
  report(checkKlavyeExamples(RULES.filter(r => !r.row.startsWith('⌃⌘ + ok'))).length > 0, 'tuş kuralı eksik (⌃⌘ + ok)');

  // girdi listesi: view.html'in yüklediği her dosya ile tuş tablosu ve çerçeve aracı listede olmalı (listeden düşen kırmızı)
  const need = [...pageAssets(root), 'view.html', 'KLAVYE.md', 'screenshots.txt', 'tools/frame.mjs', 'tools/keymap-os.mjs', 'tokens/tokens.json'];
  const listed = new Set(inputFiles(root, include));
  const missing = need.filter(f => !listed.has(f));
  console.log(`${missing.length ? 'GİRDİ LİSTESİNDE EKSİK: ' + missing.join(', ') : 'yeşil (beklenen): girdi listesi view.html\'in yüklediği her dosyayı, KLAVYE.md\'yi ve çerçeve aracını içeriyor'}`);
  if (missing.length) bad++;
  if (!pageAssets(root).some(f => /screens\/kod\.js$/.test(f)) || pageAssets(root).length < 20) { console.log('view.html ayrıştırması az dosya buldu'); bad++; }

  // 3) görüntü kümesi bozuklukları: her biri kendi geçici kopyasında
  const tmpRoot = mkdtempSync(join(tmpdir(), 'cbs19b-'));
  const mk = () => {
    const t = mkdtempSync(join(tmpRoot, 'c-'));
    for (const rel of inputFiles(root, include)) { mkdirSync(dirname(join(t, rel)), { recursive: true }); copyFileSync(join(root, rel), join(t, rel)); }
    cpSync(join(root, 'screenshots'), join(t, 'screenshots'), { recursive: true });
    return t;
  };
  const narrow = join(design, 'shots', 'pano', 'normal.dark.tr.webp'); // 1440 px'lik gerçek WebP
  const putAll = (t, buf) => { for (const n of names) writeFileSync(join(t, 'screenshots', n), buf); };
  const cases = [
    ['ekranın görüntüsü silindi', t => rmSync(join(t, 'screenshots', first)), /görüntü yok/],
    ['görüntü 2560 px\'ten dar (gerçek 1440 px WebP)', t => copyFileSync(narrow, join(t, 'screenshots', first)), /çok dar/],
    ['2559 px (VP8)', t => putAll(t, synth('VP8', 2559, 1659)), /çok dar/],
    ['2559 px (VP8L, kayıpsız)', t => putAll(t, synth('VP8L', 2559, 1659)), /çok dar/],
    ['2559 px (VP8X, genişletilmiş)', t => putAll(t, synth('VP8X', 2559, 1659)), /çok dar/],
    ['2604×40 ince şerit', t => writeFileSync(join(t, 'screenshots', first), synth('VP8', 2604, 40)), /boyutları birbirinden farklı/],
    ['ad: yanlış ekran adı', t => renameSync(join(t, 'screenshots', first), join(t, 'screenshots', 'yok-ekran.dark.tr.mac.webp')), /eşleşmiyor/],
    ['ad: tema/dil sırası', t => renameSync(join(t, 'screenshots', first), join(t, 'screenshots', first.replace('dark.tr', 'tr.dark'))), /eşleşmiyor/],
    ['ad: büyük harfli uzantı', t => renameSync(join(t, 'screenshots', first), join(t, 'screenshots', first.replace('.webp', '.WEBP'))), /eşleşmiyor/],
    ['fazladan dosya', t => copyFileSync(join(t, 'screenshots', first), join(t, 'screenshots', 'fazla.webp')), /eşleşmiyor/],
    ['ad: klasör, beklenen dosya adıyla', t => { rmSync(join(t, 'screenshots', first)); mkdirSync(join(t, 'screenshots', first)); }, /dosya değil/],
    ['ad: klasör (beklenmeyen)', t => mkdirSync(join(t, 'screenshots', 'altklasor')), /eşleşmiyor/],
    ['aynı kimlik hem listede hem dışarıda', t => writeFileSync(join(t, 'screenshots.txt'), readFileSync(join(t, 'screenshots.txt'), 'utf8') + '-pano\n'), /hem listede hem dışarıda/],
    ['bozuk dosya', t => writeFileSync(join(t, 'screenshots', first), 'RIFF'), /okunamadı/],
    ['ekran listesi boş, klasör boş', t => { writeFileSync(join(t, 'screenshots.txt'), '# boş\n'); rmSync(join(t, 'screenshots'), { recursive: true }); }, /liste boş|ekran listesi boş/],
    ['yeni ekran: listede de dışarıda da değil', t => writeFileSync(join(t, 'screenshots.txt'), readFileSync(join(t, 'screenshots.txt'), 'utf8').replace(/^-bildirimler\n/m, '')), /karar yok: bildirimler/],
    ['listede kataloğda olmayan ekran', t => writeFileSync(join(t, 'screenshots.txt'), readFileSync(join(t, 'screenshots.txt'), 'utf8') + 'hayalet\n'), /kataloğunda yok: hayalet/],
    ['eski görüntü: ekran kaynağı değişti', t => writeFileSync(join(t, 'app', 'screens', 'pano.js'), readFileSync(join(t, 'app', 'screens', 'pano.js'), 'utf8') + '\n// değişti\n'), /güncel girdileriyle üretilmemiş/],
    ['eski görüntü: DIŞARIDAKİ ekran kaynağı değişti (kod.js)', t => writeFileSync(join(t, 'app', 'screens', 'kod.js'), readFileSync(join(t, 'app', 'screens', 'kod.js'), 'utf8') + '\nF.win = () => "<p>bozuk</p>";\n'), /güncel girdileriyle üretilmemiş/],
    ['eski görüntü: KLAVYE.md değişti', t => writeFileSync(join(t, 'KLAVYE.md'), readFileSync(join(t, 'KLAVYE.md'), 'utf8') + '\nsatır\n'), /güncel girdileriyle üretilmemiş/],
    ['eski görüntü: çerçeve aracı değişti', t => writeFileSync(join(t, 'tools', 'frame.mjs'), readFileSync(join(t, 'tools', 'frame.mjs'), 'utf8') + '\n// değişti\n'), /güncel girdileriyle üretilmemiş/],
    ['eski görüntü: ortak stil değişti', t => writeFileSync(join(t, 'ui.css'), readFileSync(join(t, 'ui.css'), 'utf8') + '\n/* değişti */\n'), /güncel girdileriyle üretilmemiş/],
    ['eski görüntü: damga silindi', t => rmSync(join(t, 'screenshots', STAMP)), /INPUT\.sha256 yok/],
  ];
  try {
    for (const [name, mutate, re] of cases) {
      const t = mk(); mutate(t);
      report(checkAll(t, cat).some(x => re.test(x)), name);
    }
    // 4) 2560 px tam sınırda yeşil kalmalı (özet güncel kaldığı için başka hata yok)
    for (const kind of ['VP8', 'VP8L', 'VP8X']) {
      const t = mk(); putAll(t, synth(kind, 2560, 1659));
      const e = checkAll(t, cat); const ok = e.length === 0;
      console.log(`${ok ? 'yeşil (beklenen)' : 'KIRMIZI OLMAMALIYDI'}: tam 2560 px (${kind})${ok ? '' : ' → ' + e.join('; ')}`); if (!ok) bad++;
    }
    // 4b) Windows/Linux sayfasında izinli olmayan yazı tipi glif çizerse hata: gerçek sayfada ekili iki hata
    const b = await chromium.launch({ headless: true });
    try {
      const pg = await open(b);
      await preparePage(pg, 'win', 'screen=komut-paleti&state=normal&theme=dark&lang=tr&notes=off');
      let usage = null; try { usage = await checkFonts(pg); } catch (e) { console.log('SAĞLAM SAYFA KIRMIZI OLMAMALIYDI: ' + e.message); bad++; }
      if (usage) {
        console.log(`yeşil (beklenen): sağlam Windows sayfasında yalnız izinli aileler (${Object.entries(usage).map(([n, c]) => `${n} ${c}`).join(', ')})`);
        if (!usage['Noto Sans Math']) { console.log('oklar Noto Sans Math ile çizilmedi (alt küme boş?)'); bad++; }
        let r1 = false; try { await checkFonts(pg, ALLOWED_FAMILIES.filter(n => n !== 'Noto Sans')); } catch (e) { r1 = /Noto Sans \(/.test(e.message); }
        report(r1, 'izinli listede olmayan aile glif çizdi (Noto Sans listeden çıkarıldı)');
        await pg.evaluate(() => { const d = document.createElement('div'); d.textContent = 'serif deneme'; d.style.cssText = 'font-family:serif;position:fixed;left:0;top:0'; document.body.appendChild(d); });
        let r2 = false; try { await checkFonts(pg); } catch (e) { r2 = /izinli olmayan yazı tipi/.test(e.message); }
        report(r2, 'sayfaya sistem serif yazısı eklendi (yedek ailenin glifi)');
      }
    } finally { await b.close(); }
    // 5) komut satırının çıkış kodu: bozuk kümede 1, sağlamda 0
    const script = join(here, 'check-screenshots.mjs');
    const t = mk(); rmSync(join(t, 'screenshots', first));
    const rBad = spawnSync(process.execPath, [script, '--root', t], { encoding: 'utf8' });
    report(rBad.status === 1, 'komut satırı: bozuk kümede çıkış kodu 1');
    const t2 = mk();
    const rOk = spawnSync(process.execPath, [script, '--root', t2], { encoding: 'utf8' });
    const okGood = rOk.status === 0; console.log(`${okGood ? 'yeşil (beklenen)' : 'KIRMIZI OLMAMALIYDI'}: komut satırı: sağlam kümede çıkış kodu 0`); if (!okGood) { bad++; console.error(rOk.stderr); }
  } finally { rmSync(tmpRoot, { recursive: true, force: true }); }
  process.exit(bad ? 1 : 0);
}
if (import.meta.url === pathToFileURL(process.argv[1]).href) main().catch(e => { console.error(e); process.exit(1); });
