// cbs19b: beta görüntülerinin yapıldığı girdilerin özeti. Görüntüler bu özetle damgalanır (design/screenshots/INPUT.sha256);
// girdilerden biri değişip görüntüler yeniden üretilmezse denetim kırmızı olur.
import { createHash } from 'node:crypto';
import { readFileSync, existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

export const STAMP = 'INPUT.sha256';
export const REGEN = 'node design/tools/regen-screenshots.mjs';

/** designRoot'a göre göreli yollar: listedeki ekranların kaynağı, ortak çizim katmanı, belirteçler, tuş tablosu, çerçeve aracı, yazı tipleri. */
export function inputFiles(root, includeScreens) {
  const fonts = existsSync(join(root, 'tools', 'fonts')) ? readdirSync(join(root, 'tools', 'fonts')).sort().map(f => `tools/fonts/${f}`) : [];
  return [
    ...includeScreens.map(id => `app/screens/${id}.js`),
    'app/core.js', 'app/shell.js', 'app/data.js', 'app/render.js', 'view.html',
    'ui.css', 'icons.css', 'tokens.css', 'tokens/tokens.json', 'KLAVYE.md', 'screenshots.txt',
    'tools/frame.mjs', 'tools/keymap-os.mjs', 'tools/shoot.mjs', 'tools/probes.mjs', 'tools/pack-screenshots.py', ...fonts,
  ].sort();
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
