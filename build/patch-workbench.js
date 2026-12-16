// Adds Faustian's stylesheet (build/workbench.css) to the editor's own, and updates the checksum the
// editor keeps of that file, so it does not report the installation as corrupt.
// Running it again replaces the earlier copy. Usage: patch-workbench.js <app dir: the one holding product.json>
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const app = process.argv[2];
const KEY = 'vs/workbench/workbench.desktop.main.css';
const START = '/* faustian:start */';
const END = '/* faustian:end */';

const cssFile = path.join(app, 'out', KEY);
const productFile = path.join(app, 'product.json');
const ours = fs.readFileSync(path.join(__dirname, 'workbench.css'), 'utf8');

let css = fs.readFileSync(cssFile, 'utf8');
const at = css.indexOf(START);
if (at >= 0) { css = css.slice(0, at).replace(/\n$/, ''); }
css = `${css}\n${START}\n${ours}\n${END}\n`;
fs.writeFileSync(cssFile, css);

const product = JSON.parse(fs.readFileSync(productFile, 'utf8'));
if (product.checksums && KEY in product.checksums) {
  product.checksums[KEY] = crypto.createHash('sha256').update(css).digest('base64').replace(/=+$/, '');
  fs.writeFileSync(productFile, JSON.stringify(product, null, 2));
}
