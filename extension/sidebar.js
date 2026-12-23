// Side panel host: a webview view that shows a state object and forwards button clicks.
const vscode = require('vscode');
const i18n = require('./i18n');

class SidePanel {
  /**
   * @param {vscode.Uri} root Extension root.
   * @param {'accounts'|'chats'|'previews'} kind Which panel this is.
   * @param {(panel: SidePanel) => object} getState Returns the state to draw.
   * @param {(message: {type: string, id?: string}) => void} onAction Handles a button click.
   * @param {() => vscode.Uri[]} [extraRoots] Extra directories the panel may load images from.
   */
  constructor(root, kind, getState, onAction, extraRoots = () => []) {
    this.root = root;
    this.kind = kind;
    this.getState = getState;
    this.onAction = onAction;
    this.extraRoots = extraRoots;
    this.view = null;
    /** The same page in other views (Kod's bottom panel, shell/kod.js). @type {Set<vscode.WebviewView>} */
    this.others = new Set();
    /** The same page opened as an editor tab, when it is (see openTab). @type {vscode.WebviewPanel|null} */
    this.tab = null;
    /** The page's own script when it does not draw with side.js (docker.js, resources.js). @type {string|null} */
    this.script = null;
    /** Called when the panel becomes visible (used to refresh data). @type {() => void} */
    this.onVisible = () => {};
  }

  resolveWebviewView(view) {
    this.view = view;
    this.setUp(view.webview, false);
    view.onDidChangeVisibility(() => { if (view.visible) { this.refresh(); this.onVisible(); } });
    view.onDidDispose(() => { this.view = null; });
  }

  /** Shows the same page in another view too (Kod's Docker tab in the bottom panel). */
  addView(view) {
    this.others.add(view);
    this.setUp(view.webview, true);
    view.onDidChangeVisibility(() => { if (view.visible) { this.refresh(); this.onVisible(); } });
    view.onDidDispose(() => { this.others.delete(view); });
  }

  /**
   * Opens the same page in an editor tab, with room to read it; brings the tab forward when it is
   * already open. Both show the same state, and a change made in one redraws the other.
   * @param {string} title Tab title.
   */
  openTab(title) {
    if (this.tab) { this.tab.reveal(); return; }
    const tab = vscode.window.createWebviewPanel(`faustian.${this.kind}Tab`, title, vscode.ViewColumn.Active, { retainContextWhenHidden: true });
    this.tab = tab;
    tab.iconPath = vscode.Uri.joinPath(this.root, 'media', 'activity.svg');
    this.setUp(tab.webview, true);
    tab.onDidChangeViewState(() => { if (tab.visible) { this.refresh(); } });
    tab.onDidDispose(() => { this.tab = null; });
  }

  setUp(webview, wide) {
    webview.options = { enableScripts: true, localResourceRoots: [vscode.Uri.joinPath(this.root, 'media'), ...this.extraRoots()] };
    webview.html = this.html(webview, wide);
    webview.onDidReceiveMessage((m) => {
      if (m.type === 'ready') { this.refresh(); this.onVisible(); } else { this.onAction(m); }
    });
  }

  /** The pages showing this panel now: the side view and the tab. */
  shown() {
    return [this.view, this.tab, ...this.others].filter((v) => v && v.visible).map((v) => v.webview);
  }

  /** Redraws the panel with the current state. */
  refresh() {
    const pages = this.shown();
    if (!pages.length) { return; }
    const state = { type: 'state', ...this.getState(this) };
    for (const page of pages) { page.postMessage(state); }
  }

  /** Sends a message to the panel's page (an answer to something it asked for). */
  post(message) {
    for (const v of [this.view, this.tab, ...this.others]) { if (v) { v.webview.postMessage(message); } }
  }

  /** Address a local file can be loaded from inside this panel. */
  fileUri(file) {
    const v = this.view || this.tab;
    return v ? v.webview.asWebviewUri(vscode.Uri.file(file)).toString() : null;
  }

  html(webview, wide = false) {
    const asset = (file) => webview.asWebviewUri(vscode.Uri.joinPath(this.root, 'media', file));
    const nonce = Math.random().toString(36).slice(2) + Date.now().toString(36);
    const strings = JSON.stringify({ lang: i18n.language(), ...i18n.all() }).replace(/</g, '\\u003c');
    return `<!DOCTYPE html>
<html lang="${i18n.language()}">
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src ${webview.cspSource}; style-src ${webview.cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}';">
  <link rel="stylesheet" href="${asset('side.css')}">
</head>
<body${wide ? ' class="wide"' : ''}>
  <div id="root"></div>
  <script nonce="${nonce}">window.STR = ${strings}; window.KIND = ${JSON.stringify(this.kind)};</script>
  <script nonce="${nonce}" src="${asset(this.script || 'side.js')}"></script>
</body>
</html>`;
  }
}

module.exports = { SidePanel };
