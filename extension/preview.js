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

/** True for a web address shown in the panel instead of a file. */
const isWeb = (item) => /^https?:\/\//i.test(item);

/** The kind of preview a file gets. */
function kindOf(file) {
  if (isWeb(file)) { return 'web'; }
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
   * @param {(m: {type: string, chat: string}) => void} act Asks the chat shown to open a file or a
   *   diff of its subagent, or tells it which file or subagent was picked.
   */
  constructor(root, openFile, log, act) {
    this.root = root;
    this.openFile = openFile;
    this.log = log;
    this.act = act;
    /** What the subagent shown last looked like, so an unchanged one is not sent again. */
    this.subMark = '';
    this.panel = null;
    this.ready = false;
    /** What is shown: the chat, its files (newest first) and the subagent picked in it. */
    this.current = { chat: null, files: [], select: null, sub: null };
  }

  /**
   * Shows a chat's files. The tab is created beside the chat the first time there is something to
   * show; after that it is only updated, so switching chats never opens or closes tabs.
   * @param {{title: string, color: string}} chat
   * @param {string[]} files Newest first.
   * @param {number} chatColumn Editor column of the chat.
   * @param {string} [select] File to show (or `sub:<id>` for the subagent); the newest when left out.
   * @param {object} [sub] The chat's subagent to show, live (a transcript item).
   */
  show(chat, files, chatColumn, select, sub) {
    this.current = { chat, files, select: select || files[0] || (sub ? `sub:${sub.id}` : null), sub: sub || null };
    this.subMark = '';
    if (!this.panel) {
      if (!files.length && !sub) { return; }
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

  /** Brings the tab to the front of its group without taking the focus from the chat. */
  reveal() {
    if (this.panel && !this.panel.visible) { this.panel.reveal(this.panel.viewColumn, true); }
  }

  /**
   * A subagent of the chat shown changed: the page redraws it when it is the one picked. Unchanged
   * subagents are not sent again.
   */
  updateSub(chatId, sub) {
    if (!this.panel || !this.ready || !sub || !this.current.chat || this.current.chat.id !== chatId) { return; }
    const last = sub.tools[sub.tools.length - 1];
    const mark = [sub.id, sub.state, sub.stopReason, sub.title, sub.prompt.length, sub.report.length, sub.tools.length, sub.tools.filter((x) => x.status === 'completed' || x.status === 'failed').length, last && last.status, last && (last.output || '').length, last && last.diffs.length].join('|');
    if (mark === this.subMark) { return; }
    this.subMark = mark;
    this.current.sub = sub;
    this.panel.webview.postMessage({ type: 'sub', sub });
  }

  receive(m) {
    const chat = this.current.chat && this.current.chat.id;
    if (m.type === 'ready') { this.ready = true; this.post(); }
    else if (m.type === 'select') {
      if (this.act && chat) { this.act({ type: 'select', chat, file: m.file }); }
      this.sendContent(m.file);
    }
    else if ((m.type === 'openFile' || m.type === 'openDiff') && this.act && chat) { this.act({ ...m, chat }); }
    else if (m.type === 'open' && isWeb(m.file)) { require('./browser').openUsual(m.file); }
    else if (m.type === 'open') { this.openFile(m.file, this.panel.viewColumn); }
    else if (m.type === 'rendered') { this.log('preview rendered', m); }
  }

  /** Lets the page load the files it shows (by their folders) and its own scripts. */
  allow() {
    const folders = [...new Set(this.current.files.filter((f) => !isWeb(f)).map((f) => path.dirname(f)))].map((d) => vscode.Uri.file(d));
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
    const files = this.current.files.filter((f) => isWeb(f) || fs.existsSync(f)).map((file) => {
      const kind = kindOf(file);
      if (kind === 'web') {
        let u = null;
        try { u = new URL(file); } catch { /* shown as given */ }
        return { path: file, name: u ? (u.host + u.pathname).replace(/\/$/, '') : file, ext: '', where: u ? u.host : '', host: u ? u.host : '', kind };
      }
      const card = { path: file, name: path.basename(file), ext: path.extname(file).toLowerCase(), where: path.dirname(file).replace(HOME, '~'), kind };
      if (kind === 'image') { card.src = this.src(file); }
      else if (kind === 'text' || kind === 'markdown') { card.text = (readText(file) || '').split('\n').slice(0, 14).map((l) => l.slice(0, 60)).join('\n'); }
      return card;
    });
    this.panel.webview.postMessage({ type: 'state', chat: this.current.chat, files, select: this.current.select, sub: this.current.sub });
  }

  /** Sends the full content of the file picked in the page. */
  sendContent(file) {
    if (!this.panel) { return; }
    const sub = this.current.sub;
    if (sub && file === `sub:${sub.id}`) {
      this.current.select = file;
      this.panel.webview.postMessage({ type: 'content', file, kind: 'subagent', sub });
      return;
    }
    if (!this.current.files.includes(file)) { return; }
    this.current.select = file;
    const kind = kindOf(file);
    const message = { type: 'content', file, kind };
    try {
      if (kind === 'web') { message.url = file; }
      else if (kind === 'image' || kind === 'pdf') { message.src = this.src(file); }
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
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; img-src ${webview.cspSource} blob: data:; font-src ${webview.cspSource} data:; connect-src ${webview.cspSource}; frame-src http: https:; worker-src ${webview.cspSource} blob:; script-src 'nonce-${nonce}' ${webview.cspSource} blob: 'wasm-unsafe-eval';">
  <link rel="stylesheet" href="${asset('steps.css')}">
  <link rel="stylesheet" href="${asset('preview.css')}">
</head>
<body>
  <div id="head"></div>
  <div id="body"><div id="strip"></div><div id="main"></div></div>
  <script nonce="${nonce}">window.STR = ${strings}; Object.assign(window, ${JSON.stringify(globals)});</script>
  <script nonce="${nonce}" src="${asset('md.js')}"></script>
  <script nonce="${nonce}" src="${asset('hljs', 'highlight.min.js')}"></script>
  <script nonce="${nonce}" src="${asset('steps.js')}"></script>
  <script nonce="${nonce}" type="module" src="${asset('previewview.js')}"></script>
</body>
</html>`;
  }
}

module.exports = { PreviewPanel };
