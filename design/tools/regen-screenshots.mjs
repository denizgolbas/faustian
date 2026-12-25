// cbs19b: beta görüntülerini tek komutla yeniden üretir: node design/tools/regen-screenshots.mjs
// çerçeveli PNG'ler (frame.mjs) → WebP (pack-screenshots.py) → girdi damgası (INPUT.sha256). Tasarım ya da araç değişince bu koşulur.
// Her şey geçici bir klasörde üretilir; yalnız hepsi bitince design/screenshots/ ile yer değiştirir (yarıda ölen koşu eskisini bozmaz).
import { execFileSync } from 'node:child_process';
import { rmSync, writeFileSync, mkdirSync, mkdtempSync, renameSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { readList } from './frame.mjs';
import { inputHash, STAMP } from './screenshot-inputs.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const design = join(here, '..');
const final = join(design, 'screenshots');
const work = mkdtempSync(join(design, '.regen-'));
const step = (name, cmd, args) => {
  console.log(`> ${name}`);
  try { execFileSync(cmd, args, { stdio: 'inherit' }); } catch (e) { throw new Error(`adım başarısız: ${name} (çıkış ${e.status ?? e.signal ?? '?'}); design/screenshots/ değişmedi`); }
};
try {
  const raw = join(work, 'raw'), out = join(work, 'screenshots');
  step('çerçeveli PNG', process.execPath, [join(here, 'frame.mjs'), '--out', raw]);
  step('WebP paketi', 'python3', [join(here, 'pack-screenshots.py'), '--raw', raw, '--out', out]);
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, STAMP), inputHash(design, readList().include) + '\n');
  const old = join(work, 'old');
  if (existsSync(final)) renameSync(final, old); // iki yeniden adlandırma: arada ölürse eskisi work/old'da kalır
  renameSync(out, final);
  console.log('tamam: design/screenshots/ güncellendi, damga', STAMP);
} catch (e) { console.error(String(e.message || e)); process.exitCode = 1; }
finally { if (process.exitCode !== 1) rmSync(work, { recursive: true, force: true }); else console.error(`geçici klasör korundu: ${work}`); }
