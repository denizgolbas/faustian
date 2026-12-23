// Lets the preview panel show web pages in the editor's own integrated browser (Electron
// WebContentsView, in the browser's own session, never the workbench's): build/frame/faustian-browser.js
// goes into the workbench page, and the editor's browser service is handed to it.
// - workbench.html gets one script line (marked, replaced when run again);
// - workbench.desktop.main.js: where the browser service is built, it is put on a private global
//   (`__faustianBrowserViews`) with the editor's zoom function and the id of its Playwright service
//   (which an agent's pages are read and used through, extension/agentbrowser.js), for that script only. Code in the
//   workbench page can reach the service anyway; webviews and pages cannot (other origins).
// The checksums the editor keeps of both files are updated. It stops the build when it cannot find
// what it patches, so a new editor version is noticed at once.
// Usage: patch-browser.js <app dir: the one holding product.json>
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const MARK = '<!-- faustian-browser -->';
const LINE = `${MARK}<script src="./faustian-browser.js"></script>`;
const GLOBAL = '__faustianBrowserViews';

/**
 * The workbench script with the browser service handed out, or an error.
 * @param {string} js workbench.desktop.main.js
 * @returns {{ js?: string, error?: string }}
 */
function patchScript(js) {
  if (js.includes(`globalThis.${GLOBAL}=`)) { return { js }; }
  // The editor's zoom factor of a window, as its browser editor passes it with each layout.
  const zooms = [...new Set([...js.matchAll(/zoomFactor:([\w$]+)\(this\.window\)/g)].map((m) => m[1]))];
  if (zooms.length !== 1) { return { error: `zoom function: expected one, found ${zooms.length}` }; }
  // The browser workbench service: the one class that turns the "browserView" channel into a service
  // and keeps the main window's id next to it.
  const at = [...js.matchAll(/this\._browserViewService=[\w$]+\.toService\([\w$]+\),(?=this\._mainWindowId=)/g)];
  if (at.length !== 1) { return { error: `browser service: expected one, found ${at.length}` }; }
  // The Playwright service's id (the editor's agent browser tools reach pages through it).
  const pw = [...js.matchAll(/(?:var|let|const) ([\w$]+)=[\w$]+\("playwrightService"\)/g)];
  if (pw.length !== 1) { return { error: `playwright service: expected one, found ${pw.length}` }; }
  const end = at[0].index + at[0][0].length;
  return { js: `${js.slice(0, end)}globalThis.${GLOBAL}=Object.freeze({service:this,zoom:${zooms[0]},playwright:${pw[0][1]}}),${js.slice(end)}` };
}

/** workbench.html with the script line (once), or an error. */
function patchHtml(html) {
  const lines = html.split('\n').filter((l) => !l.includes(MARK));
  const out = lines.join('\n');
  if ((out.match(/<\/head>/g) || []).length !== 1) { return { error: 'workbench.html has no single </head>' }; }
  return { html: out.replace('</head>', `${LINE}\n\t</head>`) };
}

function main(app) {
  const fail = (why) => { console.error(`patch-browser: ${why}`); process.exit(1); };
  const HTML_KEY = 'vs/code/electron-browser/workbench/workbench.html';
  const JS_KEY = 'vs/workbench/workbench.desktop.main.js';
  const htmlFile = path.join(app, 'out', HTML_KEY);
  const jsFile = path.join(app, 'out', JS_KEY);
  const productFile = path.join(app, 'product.json');
  if (!fs.existsSync(htmlFile) || !fs.existsSync(jsFile)) { fail('the workbench files were not found'); }

  const js = patchScript(fs.readFileSync(jsFile, 'utf8'));
  if (js.error) { fail(js.error); }
  const html = patchHtml(fs.readFileSync(htmlFile, 'utf8'));
  if (html.error) { fail(html.error); }
  fs.copyFileSync(path.join(__dirname, 'frame', 'faustian-browser.js'), path.join(path.dirname(htmlFile), 'faustian-browser.js'));
  fs.writeFileSync(jsFile, js.js);
  fs.writeFileSync(htmlFile, html.html);

  const product = JSON.parse(fs.readFileSync(productFile, 'utf8'));
  for (const [key, text] of [[HTML_KEY, html.html], [JS_KEY, js.js]]) {
    if (!product.checksums || !(key in product.checksums)) { fail(`product.json keeps no checksum for ${key}`); }
    product.checksums[key] = crypto.createHash('sha256').update(text).digest('base64').replace(/=+$/, '');
  }
  fs.writeFileSync(productFile, JSON.stringify(product, null, 2));
}

if (require.main === module) { main(process.argv[2]); }
module.exports = { patchScript, patchHtml, GLOBAL };
