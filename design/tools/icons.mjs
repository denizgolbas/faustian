// İkon üretici (k4asqg). design/icons/kaynak.json'daki eşlemeye göre Lucide SVG'lerinden design/icons.css yazar.
// Kaynak: lucide-static (ISC; Feather'dan türeyenler MIT). Lisans: design/icons/LICENSE-lucide.txt.
// Değişiklik: yalnız çizgi kalınlığı (kaynak.json "$cizgi") ve maske için stroke=black; çizimler olduğu gibi.
// Kullanım:
//   mkdir /tmp/k4icons && cd /tmp/k4icons && npm pack lucide-static@1.96.0 && tar -xzf lucide-static-1.96.0.tgz
//   node design/tools/icons.mjs /tmp/k4icons/package/icons
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const design = join(dirname(fileURLToPath(import.meta.url)), '..');
const src = process.argv[2];
if (!src || !existsSync(src)) { console.error('kullanım: node icons.mjs <lucide-static/icons klasörü>'); process.exit(2); }
const map = JSON.parse(readFileSync(join(design, 'icons', 'kaynak.json'), 'utf8'));
const stroke = map.$cizgi || 2;

const enc = s => s.replace(/"/g, "'").replace(/\s+/g, ' ').replace(/> </g, '><').trim()
  .replace(/%/g, '%25').replace(/#/g, '%23').replace(/</g, '%3C').replace(/>/g, '%3E');

const out = [
  `/* Faustian v3 · ikonlar. Lucide (ISC; Feather türevleri MIT), design/icons/LICENSE-lucide.txt. ${stroke} çizgi, 24'lük kutu, maske ile currentColor alır. ÜRETİLDİ: node design/tools/icons.mjs <lucide-static/icons>; elle düzenlemeyin, eşleme design/icons/kaynak.json. */`,
  '.ic{display:inline-block;flex:none;width:16px;height:16px;background:currentColor;-webkit-mask:var(--i) center/contain no-repeat;mask:var(--i) center/contain no-repeat;vertical-align:-3px}',
  '.ic.xs{width:12px;height:12px;vertical-align:-1px}.ic.sm{width:14px;height:14px;vertical-align:-2px}.ic.lg{width:18px;height:18px}.ic.xl{width:24px;height:24px}.ic.xxl{width:32px;height:32px}',
];
let n = 0;
for (const [name, lucide] of Object.entries(map.ikonlar)) {
  const file = join(src, lucide + '.svg');
  if (!existsSync(file)) { console.error(`yok: ${lucide} (${name})`); process.exit(1); }
  const svg = readFileSync(file, 'utf8');
  const body = svg.replace(/<!--[\s\S]*?-->/g, '').replace(/^[\s\S]*?<svg[^>]*>/, '').replace(/<\/svg>[\s\S]*$/, '');
  const full = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`;
  out.push(`.ic-${name}{--i:url("data:image/svg+xml,${enc(full)}")}`);
  n++;
}
writeFileSync(join(design, 'icons.css'), out.join('\n') + '\n');
console.log(`${n} ikon → design/icons.css`);
