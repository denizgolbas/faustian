// The preview panel: one tab beside the chats that shows the files produced by the agent of the
// chat in front. Every chat keeps its own list; switching chats switches what the panel shows.
const vscode = require('vscode');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { readTable } = require('./tables');
const i18n = require('./i18n');

const HOME = os.homedir();
const IMAGES = new Set(['.png', '.jpg', '.jpeg', '.gif', '.webp', '.svg']);
const TABLES = new Set(['.xlsx', '.xlsm', '.csv', '.tsv']);
const TEXT_LIMIT = 400 * 1024;

/** The kind of preview a file gets. */
function kindOf(file) {
  const ext = path.extname(file).toLowerCase();
  if (IMAGES.has(ext)) { return 'image'; }
  if (ext === '.pdf') { return 'pdf'; }
  if (TABLES.has(ext)) { return 'table'; }
  if (ext === '.md' || ext === '.markdown') { return 'markdown'; }
  return 'text';
}

/** The text of a file, or `null` when it is too large or not text. */
function readText(file, limit = TEXT_LIMIT) {
  try {
    if (fs.statSync(file).size > limit) { return null; }
    const text = fs.readFileSync(file, 'utf8');
    return text.includes('\u0000') ? null : text;
  } catch {
    return null;
  }
}

class PreviewPanel {
  /**
   * @param {vscode.Uri} root Extension root.
   * @param {(file: string, viewColumn: number) => void} openFile Opens a file in its full viewer.
   * @param {(...parts: any[]) => void} log
   */
  constructor(root, openFile, log) {
    this.root = root;
    this.openFile = openFile;
    this.log = log;
    this.panel = null;
    this.ready = false;
    /** What is shown: the chat and its files, newest first. */
    this.current = { chat: null, files: [], select: null };
  }

  /**
   * Shows a chat's files. The tab is created beside the chat the first time there is something to
   * show; after that it is only updated, so switching chats never opens or closes tabs.
   * @param {{title: string, color: string}} chat
   * @param {string[]} files Newest first.
   * @param {number} chatColumn Editor column of the chat.
   * @param {string} [select] File to show; the newest when left out.
   */
  show(chat, files, chatColumn, select) {
    this.current = { chat, files, select: select || files[0] || null };
    if (!this.panel) {
      if (!files.length) { return; }
      this.panel = vscode.window.createWebviewPanel('faustianPreview', i18n.t('previewTitle'), { viewColumn: (chatColumn || 1) + 1, preserveFocus: true }, { enableScripts: true, retainContextWhenHidden: true });
      this.panel.iconPath = new vscode.ThemeIcon('eye');
      this.panel.webview.onDidReceiveMessage((m) => this.receive(m));
      this.panel.onDidDispose(() => { this.panel = null; this.ready = false; });
      this.allow();
      this.panel.webview.html = this.html(this.panel.webview);
      return;
    }
    this.allow();
    this.post();
  }

  receive(m) {
    if (m.type === 'ready') { this.ready = true; this.post(); }
    else if (m.type === 'select') { this.sendContent(m.file); }
    else if (m.type === 'open') { this.openFile(m.file, this.panel.viewColumn); }
    else if (m.type === 'rendered') { this.log('preview rendered', m); }
  }

  /** Lets the page load the files it shows (by their folders) and its own scripts. */
  allow() {
    const folders = [...new Set(this.current.files.map((f) => path.dirname(f)))].map((d) => vscode.Uri.file(d));
    this.panel.webview.options = { enableScripts: true, localResourceRoots: [vscode.Uri.joinPath(this.root, 'media'), ...folders] };
  }

  /** Address of a file for the page; the modified time makes a rewritten file show its new content. */
  src(file) {
    let version = 0;
    try { version = Math.round(fs.statSync(file).mtimeMs); } catch { /* shown as missing by the page */ }
    return `${this.panel.webview.asWebviewUri(vscode.Uri.file(file))}?v=${version}`;
  }

  /** Sends the list of files with what the strip needs: a small image or the first lines of text. */
  post() {
    if (!this.panel || !this.ready) { return; }
    const files = this.current.files.filter((f) => fs.existsSync(f)).map((file) => {
      const kind = kindOf(file);
      const card = { path: file, name: path.basename(file), ext: path.extname(file).toLowerCase(), where: path.dirname(file).replace(HOME, '~'), kind };
      if (kind === 'image') { card.src = this.src(file); }
      else if (kind === 'text' || kind === 'markdown') { card.text = (readText(file) || '').split('\n').slice(0, 14).map((l) => l.slice(0, 60)).join('\n'); }
      return card;
    });
    this.panel.webview.postMessage({ type: 'state', chat: this.current.chat, files, select: this.current.select });
  }

  /** Sends the full content of the file picked in the page. */
  sendContent(file) {
    if (!this.panel || !this.current.files.includes(file)) { return; }
    this.current.select = file;
    const kind = kindOf(file);
    const message = { type: 'content', file, kind };
    try {
      if (kind === 'image' || kind === 'pdf') { message.src = this.src(file); }
      else if (kind === 'table') { message.table = readTable(file); }
      else {
        message.text = readText(file);
        if (message.text === null) { message.kind = 'none'; }
      }
    } catch (err) {
      this.log('preview content failed', { file, error: String(err && err.message || err) });
      message.kind = 'none';
    }
    this.panel.webview.postMessage(message);
  }

  dispose() {
    if (this.panel) { this.panel.dispose(); }
  }

  html(webview) {
    const asset = (...parts) => webview.asWebviewUri(vscode.Uri.joinPath(this.root, 'media', ...parts)).toString();
    const nonce = Math.random().toString(36).slice(2) + Date.now().toString(36);
    const globals = { PDFJS_URL: asset('pdfjs', 'pdf.min.mjs'), PDFJS_WORKER_URL: asset('pdfjs', 'pdf.worker.min.mjs') };
    const strings = JSON.stringify({ lang: i18n.language(), ...i18n.all() }).replace(/</g, '\\u003c');
    return `<!DOCTYPE html>
<html>
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; img-src ${webview.cspSource} blob: data:; font-src ${webview.cspSource} data:; connect-src ${webview.cspSource}; worker-src ${webview.cspSource} blob:; script-src 'nonce-${nonce}' ${webview.cspSource} blob: 'wasm-unsafe-eval';">
  <link rel="stylesheet" href="${asset('preview.css')}">
</head>
<body>
  <div id="head"></div>
  <div id="body"><div id="strip"></div><div id="main"></div></div>
  <script nonce="${nonce}">window.STR = ${strings}; Object.assign(window, ${JSON.stringify(globals)});</script>
  <script nonce="${nonce}" src="${asset('md.js')}"></script>
  <script nonce="${nonce}" src="${asset('hljs', 'highlight.min.js')}"></script>
  <script nonce="${nonce}" type="module" src="${asset('previewview.js')}"></script>
</body>
</html>`;
  }
}

module.exports = { PreviewPanel };
