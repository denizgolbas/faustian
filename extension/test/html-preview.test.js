// The preview panel's HTML pages: htmlserve.js serves an HTML file's folder on this computer only.
// A scratch folder with a page, files beside it, a dot file and a file outside it; the page and
// what is beside it are given, and nothing else is.
// Run: node test/html-preview.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const serve = require('../htmlserve');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };

async function main() {
  const root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-htmlpreview-')));
  const site = path.join(root, 'site');
  fs.mkdirSync(path.join(site, 'img'), { recursive: true });
  fs.writeFileSync(path.join(site, 'index.html'), '<!doctype html><link rel="stylesheet" href="style.css"><script src="app.js"></script><h1>Hi</h1>');
  fs.writeFileSync(path.join(site, 'style.css'), 'h1 { color: red; }');
  fs.writeFileSync(path.join(site, 'app.js'), 'document.title = "ran";');
  fs.writeFileSync(path.join(site, 'img', 'dot.svg'), '<svg xmlns="http://www.w3.org/2000/svg"/>');
  fs.writeFileSync(path.join(site, '.env'), 'TOKEN=SECRET');
  fs.writeFileSync(path.join(site, 'boşluklu ad.html'), '<p>spaces</p>');
  fs.writeFileSync(path.join(root, 'outside.txt'), 'OUTSIDE');
  try { fs.symlinkSync(path.join(root, 'outside.txt'), path.join(site, 'link.txt')); } catch { /* no links here */ }

  check('only .html and .htm are pages', serve.isPage('/a/b.html') && serve.isPage('/a/B.HTM') && !serve.isPage('/a/b.md') && !serve.isPage(''));
  check('a file that is not a page gets no address', (await serve.urlFor(path.join(site, 'style.css'))) === null);
  check('a file that does not exist gets no address', (await serve.urlFor(path.join(site, 'nope.html'))) === null);

  const url = await serve.urlFor(path.join(site, 'index.html'));
  const at = new URL(url);
  const base = `${at.origin}${at.pathname.replace(/[^/]+$/, '')}`;
  check('the address is on this computer only, behind a random word', at.hostname === '127.0.0.1' && /^\/[0-9a-f]{32}\/index\.html$/.test(at.pathname), url);
  const get = async (u, init) => { const r = await fetch(u, init); return { status: r.status, type: r.headers.get('content-type') || '', cache: r.headers.get('cache-control') || '', text: await r.text() }; };

  const page = await get(url);
  check('the page is given as HTML, not kept', page.status === 200 && /^text\/html/.test(page.type) && page.cache === 'no-store' && /<h1>Hi<\/h1>/.test(page.text), JSON.stringify(page).slice(0, 200));
  const css = await get(base + 'style.css');
  const js = await get(base + 'app.js');
  const svg = await get(base + 'img/dot.svg');
  check('the files beside it load with their types', css.status === 200 && /^text\/css/.test(css.type) && js.status === 200 && /^text\/javascript/.test(js.type) && svg.status === 200 && svg.type === 'image/svg+xml', [css.type, js.type, svg.type].join());
  const spaced = await serve.urlFor(path.join(site, 'boşluklu ad.html'));
  check('a name with spaces and letters outside ASCII works', (await get(spaced)).text === '<p>spaces</p>', spaced);
  check('the same folder keeps its word', new URL(spaced).pathname.split('/')[1] === at.pathname.split('/')[1]);

  check('a dot file is not given', (await get(base + '.env')).status === 404);
  check('nothing above the folder is given', (await get(base + '../outside.txt')).status === 404 && (await get(base + '%2e%2e/outside.txt')).status === 404 && (await get(base + '..%2foutside.txt')).status === 404);
  if (fs.existsSync(path.join(site, 'link.txt'))) { check('a link that leads out of the folder is not followed', (await get(base + 'link.txt')).status === 404); }
  check('a wrong word gives nothing', (await get(`${at.origin}/${'0'.repeat(32)}/index.html`)).status === 404 && (await get(`${at.origin}/index.html`)).status === 404);
  check('a folder itself gives nothing (no listing)', (await get(base)).status === 404 && (await get(base + 'img')).status === 404);
  check('nothing is written: POST and PUT are refused', (await get(url, { method: 'POST', body: 'x' })).status === 405 && (await get(url, { method: 'PUT', body: 'x' })).status === 405);

  const before = at.search;
  await new Promise((r) => setTimeout(r, 20));
  fs.writeFileSync(path.join(site, 'index.html'), '<h1>Changed</h1>');
  fs.utimesSync(path.join(site, 'index.html'), new Date(), new Date(Date.now() + 5000));
  const again = await serve.urlFor(path.join(site, 'index.html'));
  check('a page written again gets a new address, so it is loaded again', new URL(again).search !== before && (await get(again)).text === '<h1>Changed</h1>', again);

  serve.stop();
  let down = false;
  try { await fetch(url); } catch { down = true; }
  check('stopped: the address no longer answers', down);
  fs.rmSync(root, { recursive: true, force: true });
  console.log(`\nhtml preview: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
