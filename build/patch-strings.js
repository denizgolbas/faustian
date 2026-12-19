// The base editor names itself in its interface strings ("Please reload VSCodium…"); Faustian's name goes in
// its place. Links and file names that contain the word (github.com/VSCodium/…, VSCodium.app) are left alone.
// These string files are not among those the editor keeps checksums of. Usage: patch-strings.js <app dir>
const fs = require('fs');
const path = require('path');

const app = process.argv[2];
const NAME = /(?<![\w/.-])VSCodium(?![\w/-]|\.\w)/g;
let total = 0;
for (const file of ['nls.messages.json', 'nls.messages.js']) {
  const full = path.join(app, 'out', file);
  if (!fs.existsSync(full)) { continue; }
  const text = fs.readFileSync(full, 'utf8');
  let count = 0;
  const next = text.replace(NAME, () => { count++; return 'Faustian'; });
  if (count) { fs.writeFileSync(full, next); }
  total += count;
}
console.log(`patch-strings: ${total} names replaced`);
