// cbs19b: beta görüntülerinin yapıldığı girdilerin özeti. Görüntüler bu özetle damgalanır (design/screenshots/INPUT.sha256);
// girdilerden biri değişip görüntüler yeniden üretilmezse denetim kırmızı olur.
import { createHash } from 'node:crypto';
import { readFileSync, existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

export const STAMP = 'INPUT.sha256';
export const REGEN = 'node design/tools/regen-screenshots.mjs';

/** view.html'in her çizimde yüklediği dosyalar (stil sayfaları ve betikler; listeden değil sayfadan okunur). */
export function pageAssets(root) {
  const html = readFileSync(join(root, 'view.html'), 'utf8');
  return [...html.matchAll(/<(?:script[^>]*\ssrc|link[^>]*\shref)="([^"#?:]+)"/g)].map(m => m[1]);
}

/** designRoot'a göre göreli yollar: view.html'in yüklediği her dosya (20 ekran kaynağı dahil), belirteç kaynağı, tuş tablosu,
 *  ekran listesi, çerçeve aracı ve yardımcıları, yazı tipleri. includeScreens eski imza için durur; liste sayfadan çıkar. */
export function inputFiles(root, includeScreens) { // eslint-disable-line no-unused-vars
  const fonts = existsSync(join(root, 'tools', 'fonts')) ? readdirSync(join(root, 'tools', 'fonts')).sort().filter(f => /\.woff$/.test(f)).map(f => `tools/fonts/${f}`) : [];
  return [...new Set([
    'view.html', ...pageAssets(root), 'tokens/tokens.json', 'KLAVYE.md', 'screenshots.txt',
    'tools/frame.mjs', 'tools/keymap-os.mjs', 'tools/shoot.mjs', 'tools/probes.mjs', 'tools/pack-screenshots.py', ...fonts,
  ])].sort();
}

/** Satır sonu (CRLF) farkı özeti değiştirmesin diye metin dosyaları normalleştirilir; yazı tipleri ikilidir, olduğu gibi. */
export function inputHash(root, includeScreens) {
  const h = createHash('sha256');
  for (const rel of inputFiles(root, includeScreens)) {
    let buf = existsSync(join(root, rel)) ? readFileSync(join(root, rel)) : Buffer.from('<yok>');
    if (!/\.woff$/.test(rel)) buf = Buffer.from(buf.toString('utf8').replace(/\r\n/g, '\n'));
    h.update(rel + '\0').update(buf).update('\0');
  }
  return h.digest('hex');
}
