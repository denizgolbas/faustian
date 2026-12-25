// cbs19b: beta görüntülerini tek komutla yeniden üretir: node design/tools/regen-screenshots.mjs
// çerçeveli PNG'ler (frame.mjs) → WebP (pack-screenshots.py) → girdi damgası (INPUT.sha256). Tasarım ya da araç değişince bu koşulur.
import { execFileSync } from 'node:child_process';
import { rmSync, writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { readList } from './frame.mjs';
import { inputHash, STAMP } from './screenshot-inputs.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const design = join(here, '..');
rmSync(join(design, 'shots-raw', 'screenshots'), { recursive: true, force: true });
rmSync(join(design, 'screenshots'), { recursive: true, force: true });
execFileSync(process.execPath, [join(here, 'frame.mjs')], { stdio: 'inherit' });
execFileSync('python3', [join(here, 'pack-screenshots.py')], { stdio: 'inherit' });
mkdirSync(join(design, 'screenshots'), { recursive: true });
writeFileSync(join(design, 'screenshots', STAMP), inputHash(design, readList().include) + '\n');
console.log('damga yazıldı:', join('design', 'screenshots', STAMP));
