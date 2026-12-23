// The preview (preview.js, with media/previewview.js, browsercard.js and the rest of its page code)
// inside the shell: in Ajanlar's right column instead of a tab of its own. Nothing of the preview is
// copied here. This file gives PreviewPanel a stand-in for its WebviewPanel (PreviewHost, as
// ChatHost does for a chat), whose messages go through the shell page's Ajanlar code, which mounts
// the preview's page code in a box over the column (media/shell/areas/ajanlar.js).
//
// - The shell page cannot be handed the folders of a chat's files (changing a webview's resource
//   roots loads it again), so pictures and PDFs go to it as data, cut to a size.
// - The preview's styles are written for a page of their own: they are scoped here, rule by rule,
//   under the box's class, as every area's CSS is (test/shell.test.js), and their animations renamed.
// - A browser card's page is the editor's own browser laid over the card (build/frame/
//   faustian-browser.js); browsercard.js cuts it to what the card shows and hides it under the
//   shell's menus and layers.
const vscode = require('vscode');
const fs = require('fs');
const path = require('path');
const i18n = require('../i18n');

/** The box the preview is drawn in (an Ajanlar element of the shell page). */
const ROOT = '.ajanlar.a-pvbox';
/** The preview's page code, loaded in this order into the shell page; previewview.js last, as a module. */
const SCRIPTS = ['md.js', 'hljs/highlight.min.js', 'steps.js', 'dockerview.js', 'browsercard.js'];
const MODULE = 'previewview.js';
const STYLES = ['steps.css', 'preview.css', 'browsercard.css'];
/** What of the extension's media the shell page loads for it (inside its resource root, media/: shell/window.js). */
const MEDIA = [...SCRIPTS.map((s) => s.split('/')[0]), MODULE, 'pdfjs'];
const MIME = { '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.gif': 'image/gif', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.pdf': 'application/pdf' };
/** The largest file sent as data: a strip card's picture, and a file shown in full. */
const MAX_THUMB = 300 * 1024;
const MAX_FULL = 30 * 1024 * 1024;

/**
 * One selector of the preview's CSS under `root`: the page's own elements (html, body, :root) become
 * the box; `body.vscode-light …` the box inside a light theme's body; anything else is inside the box.
 */
function scopeSelector(sel, root) {
  const m = /^(:root|html|body)((?:[.#[:][^\s>+~]*)?)(.*)$/.exec(sel);
  if (m && !/^[\w-]/.test(m[3])) {
    const qual = m[1] === ':root' ? '' : m[2];
    return `${root}${qual ? `:is(${m[1]}${qual} *)` : ''}${m[3]}`;
  }
  return `${root} ${sel}`;
}

/**
 * A page's CSS with every rule under `root` (inside @media and @supports too), and its @keyframes
 * renamed with `prefix` (they are global names), with the animations that use them.
 */
function scopeCss(css, root = ROOT, prefix = 'pv-') {
  const text = String(css).replace(/\/\*[\s\S]*?\*\//g, '');
  const names = [...text.matchAll(/@(?:-\w+-)?keyframes\s+([\w-]+)/g)].map((m) => m[1]);
  let out = '';
  const frames = [];
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (ch === '{') {
      const prelude = text.slice(start, i).trim();
      if (prelude.startsWith('@')) {
        const kf = /^@(-\w+-)?keyframes/.test(prelude);
        frames.push(kf ? 'keyframes' : 'at');
        out += `${kf ? prelude.replace(/(keyframes\s+)([\w-]+)/, (_, k, n) => `${k}${prefix}${n}`) : prelude} {`;
      } else if (frames.includes('keyframes')) {
        frames.push('step');
        out += `${prelude} {`;
      } else {
        frames.push('rule');
        out += `${[...new Set(prelude.split(',').map((x) => x.trim()).filter(Boolean).map((x) => scopeSelector(x, root)))].join(', ')} {`;
      }
      start = i + 1;
    } else if (ch === '}') {
      const top = frames.pop();
      let body = text.slice(start, i);
      if (top === 'rule' || top === 'step') {
        body = body.replace(/(animation(?:-name)?\s*:)([^;]*)/g, (_, k, v) => k + v.replace(/[\w-]+/g, (w) => (names.includes(w) ? prefix + w : w)));
        out += `${body.trim()} }\n`;
      } else { out += '}\n'; }
      start = i + 1;
    } else if (ch === ';' && frames[frames.length - 1] !== 'rule' && frames[frames.length - 1] !== 'step') {
      // A statement at the top or in a group (@import, @charset): not for a box, dropped.
      start = i + 1;
    }
  }
  return out;
}

/**
 * The preview's stand-in for a WebviewPanel: what PreviewPanel uses of one. Its page is the preview
 * code the shell page mounts in Ajanlar's column; messages go both ways through Ajanlar's own.
 */
class PreviewHost {
  /** @param {{ shell: import('./window').Shell, route: string, media: string }} area Ajanlar (shell/areas/ajanlar.js) */
  constructor(area) {
    this.area = area;
    this.title = '';
    this.iconPath = null;
    this.viewColumn = undefined;
    this.handlers = [];
    this.disposers = [];
    this.viewHandlers = [];
    this.gone = false;
    this.cache = new Map();
    const host = this;
    this.webview = {
      options: {},
      get cspSource() { return host.area.shell.panel ? host.area.shell.panel.webview.cspSource : ''; },
      asWebviewUri: (uri) => (host.area.shell.panel ? host.area.shell.panel.webview.asWebviewUri(uri) : uri),
      get html() { return ''; },
      // PreviewPanel sets its page once: the shell page mounts the preview's code instead.
      set html(_) { host.mount(); },
      postMessage: (msg) => { if (!host.gone) { host.area.shell.postArea('ajanlar', { op: 'pv', msg }); } return Promise.resolve(!host.gone); },
      onDidReceiveMessage: (cb) => { host.handlers.push(cb); return { dispose() {} }; },
    };
  }

  /** In sight while Ajanlar shows a chat in the shell's tab in front. */
  get visible() { const s = this.area.shell; return !this.gone && s.shown() && s.area === 'ajanlar' && this.area.route === 'chat'; }
  get active() { return this.visible; }
  /** Brings the preview forward: Ajanlar's right column shows it (its other tabs give way). */
  reveal() { if (!this.gone) { this.area.shell.postArea('ajanlar', { op: 'rightTab', tab: 'preview' }); } }
  onDidChangeViewState(cb) { this.viewHandlers.push(cb); return { dispose() {} }; }
  viewChanged() { for (const cb of this.viewHandlers) { try { cb({ webviewPanel: this }); } catch { /* a listener's own error */ } } }
  onDidDispose(cb) { this.disposers.push(cb); return { dispose() {} }; }
  dispose() {
    if (this.gone) { return; }
    this.gone = true;
    for (const cb of this.disposers.splice(0)) { try { cb(); } catch { /* the others still run */ } }
  }

  /** What the shell page needs to mount the preview: its styles (scoped), its scripts, its words. */
  mountMessage() {
    const media = this.area.media;
    const uri = (f) => this.webview.asWebviewUri(vscode.Uri.file(path.join(media, ...f.split('/')))).toString();
    // One text: an animation may be named in one file and used in another.
    if (!this.css) { this.css = scopeCss(STYLES.map((f) => fs.readFileSync(path.join(media, f), 'utf8')).join('\n')); }
    return {
      op: 'pvMount', css: this.css, scripts: SCRIPTS.map(uri), module: uri(MODULE),
      strings: { lang: i18n.language(), ...i18n.all() },
      globals: { PDFJS_URL: uri('pdfjs/pdf.min.mjs'), PDFJS_WORKER_URL: uri('pdfjs/pdf.worker.min.mjs') },
    };
  }

  /** Has the shell page mount the preview (again, after the page was loaded again). */
  mount() { if (!this.gone && this.area.shell.panel) { this.area.shell.postArea('ajanlar', this.mountMessage()); } }

  /**
   * A message of the preview's page. A file opened from it opens in Kod, beside the code; the rest
   * goes to PreviewPanel, which checks it as it checks its own tab's.
   */
  receive(msg) {
    if (this.gone || !msg || typeof msg !== 'object' || Array.isArray(msg) || typeof msg.type !== 'string') { return; }
    const toKod = (msg.type === 'open' && typeof msg.file === 'string' && !/^(sim|run|dk|web):|^https?:/i.test(msg.file)) || msg.type === 'openFile' || msg.type === 'openDiff';
    const pass = () => { for (const cb of this.handlers) { cb(msg); } };
    if (toKod) { Promise.resolve(this.area.shell.setArea('kod')).then(pass, pass); } else { pass(); }
  }

  /**
   * A picture or a PDF as a data: address ('' for a file of another kind, one too large, or gone);
   * kept while the file is unchanged.
   */
  dataSrc(file, thumb) {
    const mime = MIME[path.extname(file).toLowerCase()];
    if (!mime || (thumb && mime === 'application/pdf')) { return ''; }
    let st;
    try { st = fs.statSync(file); } catch { return ''; }
    if (st.size > (thumb ? MAX_THUMB : MAX_FULL)) { return ''; }
    const hit = this.cache.get(file);
    if (hit && hit.mtime === st.mtimeMs) { return hit.src; }
    let src = '';
    try { src = `data:${mime};base64,${fs.readFileSync(file).toString('base64')}`; } catch { return ''; }
    this.cache.set(file, { mtime: st.mtimeMs, src });
    // A few are kept: the newest.
    while (this.cache.size > 12) { this.cache.delete(this.cache.keys().next().value); }
    return src;
  }
}

module.exports = { PreviewHost, scopeCss, scopeSelector, ROOT, SCRIPTS, MODULE, STYLES, MEDIA, MAX_THUMB, MAX_FULL };
