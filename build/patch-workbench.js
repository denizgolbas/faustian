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

// The base editor's own "Shell Command: Install 'faustian' command in PATH" (and its Uninstall)
// links into /usr/local/bin with an administrator prompt. Faustian's own Install 'faustian' Command
// does the same without one, so the base editor's pair is taken out of the command palette.
const JS_KEY = 'vs/workbench/workbench.desktop.main.js';
const jsFile = path.join(app, 'out', JS_KEY);
let js = fs.readFileSync(jsFile, 'utf8');
let hidden = 0;
js = js.replace(/(id:"workbench\.action\.(?:un)?installCommandLine",[^;]{0,300}?)f1:!0/g, (all, head) => { hidden++; return `${head}f1:!1`; });
// On macOS the install is also put in the palette directly, under two conditions ("…and optionally
// 'copilot' commands"), and its menu registration alone would list it there too. Both go; the
// command itself stays registered (another action runs it), so nothing that calls it breaks.
js = js.replace(/(\{let ([\w$]+)=new [\w$]+;return )([\w$]+)\(([\w$]+)\.addCommand\(\2\.desc\),[^;]*?"Install '\{0\}' and optionally 'copilot' commands in PATH"[^;]*?\)\)\}/, (all, head, desc, combine) => { hidden++; return `${head}${combine}()}`; });
if (hidden) {
  fs.writeFileSync(jsFile, js);
  const product2 = JSON.parse(fs.readFileSync(productFile, 'utf8'));
  if (product2.checksums && JS_KEY in product2.checksums) {
    product2.checksums[JS_KEY] = crypto.createHash('sha256').update(js).digest('base64').replace(/=+$/, '');
    fs.writeFileSync(productFile, JSON.stringify(product2, null, 2));
  }
} else if (/workbench\.action\.installCommandLine/.test(js) && !/id:"workbench\.action\.installCommandLine",[^;]{0,300}?f1:!1/.test(js)) {
  console.warn('patch-workbench: the base editor\'s shell command install could not be hidden; its definition changed');
}
