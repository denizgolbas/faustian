// Adds Faustian's top bar (build/frame/) to the editor's workbench page, and updates the checksum
// the editor keeps of that page, so it does not report the installation as corrupt.
// Running it again replaces the earlier line. It stops the build when it cannot find what it patches.
// Usage: patch-frame.js <app dir: the one holding product.json>
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const app = process.argv[2];
const KEY = 'vs/code/electron-browser/workbench/workbench.html';
const dir = path.join(app, 'out', path.dirname(KEY));
const htmlFile = path.join(app, 'out', KEY);
const productFile = path.join(app, 'product.json');
const LINE = '<!-- faustian --><link rel="stylesheet" href="./faustian-frame.css"><script src="./faustian-frame.js"></script>';

const fail = (why) => { console.error(`patch-frame: ${why}`); process.exit(1); };
if (!fs.existsSync(htmlFile)) { fail(`${KEY} not found`); }
for (const f of ['faustian-frame.js', 'faustian-frame.css']) { fs.copyFileSync(path.join(__dirname, 'frame', f), path.join(dir, f)); }
// The bar's logos: Faustian's and the tools' (the same files the extension uses).
const logos = path.join(dir, 'faustian-logos');
fs.mkdirSync(logos, { recursive: true });
fs.copyFileSync(path.join(__dirname, '..', 'assets', 'icon.svg'), path.join(logos, 'faustian.svg'));
const tools = path.join(__dirname, '..', 'extension', 'media', 'tools');
for (const f of fs.readdirSync(tools).filter((x) => x.endsWith('.svg'))) { fs.copyFileSync(path.join(tools, f), path.join(logos, f)); }

let html = fs.readFileSync(htmlFile, 'utf8').split('\n').filter((l) => !l.includes('<!-- faustian -->')).join('\n');
if ((html.match(/<\/head>/g) || []).length !== 1) { fail('workbench.html has no single </head>'); }
html = html.replace('</head>', `${LINE}\n\t</head>`);
fs.writeFileSync(htmlFile, html);

// The title bar's height: the mockups' bar is 52 px, the editor's own custom title bar 35 (decision Q1:
// one targeted patch, which stops the build when it cannot find its target). The constant is found by
// where it is used, the title bar's minimumHeight: `isCommandCenterVisible||x?NAME:30`; then its one
// definition `NAME=35` becomes 52. The window lights (macOS) and the window controls overlay (Windows)
// follow, since the editor tells the main process the height it uses.
const HEIGHT = 52;
const JS_KEY = 'vs/workbench/workbench.desktop.main.js';
const jsFile = path.join(app, 'out', JS_KEY);
let js = fs.readFileSync(jsFile, 'utf8');
const use = [...js.matchAll(/isCommandCenterVisible\|\|[\w$]+\?([\w$]+):30/g)];
if (use.length !== 1) { fail(`title bar height: expected one use of the height constant, found ${use.length}`); }
const name = use[0][1].replace(/\$/g, '\\$');
const defs = [...js.matchAll(new RegExp(`([,;{\\s]|\\b(?:var|let|const) )${name}=(35|${HEIGHT})(?=[,;])`, 'g'))];
if (defs.length !== 1) { fail(`title bar height: expected one definition of ${use[0][1]}, found ${defs.length}`); }
js = js.replace(new RegExp(`([,;{\\s]|\\b(?:var|let|const) )${name}=(35|${HEIGHT})(?=[,;])`), `$1${use[0][1]}=${HEIGHT}`);
fs.writeFileSync(jsFile, js);

const product = JSON.parse(fs.readFileSync(productFile, 'utf8'));
for (const [key, text] of [[KEY, html], [JS_KEY, js]]) {
  if (!product.checksums || !(key in product.checksums)) { fail(`product.json keeps no checksum for ${key}`); }
  product.checksums[key] = crypto.createHash('sha256').update(text).digest('base64').replace(/=+$/, '');
}
fs.writeFileSync(productFile, JSON.stringify(product, null, 2));
