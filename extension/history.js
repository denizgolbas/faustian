// The History tab: every account's earlier chats in a full editor tab, with filters, cards that
// show each chat's first message, and a preview of the chosen one.
const vscode = require('vscode');
const i18n = require('./i18n');

class HistoryPanel {
  /**
   * @param {vscode.Uri} root Extension root.
   * @param {() => object} getState The Chats panel state (accounts and chats).
   * @param {(ids: {id: string, account: string}[]) => Record<string, string>} getFirsts First messages of the given chats.
   * @param {(message: object) => void} onAction Continue, continue with another account, show the folder.
   */
  constructor(root, getState, getFirsts, onAction) {
    this.root = root;
    this.getState = getState;
    this.getFirsts = getFirsts;
    this.onAction = onAction;
    this.panel = null;
    this.ready = false;
    /** The part shown first: the chats or the statistics. */
    this.view = 'chats';
  }

  /**
   * Opens the tab, or brings it to the front, on the chats or on the statistics.
   * @param {'chats'|'stats'} [view]
   */
  show(view = 'chats') {
    this.view = view;
    if (this.panel) { this.panel.reveal(); this.asked = true; if (this.ready) { this.panel.webview.postMessage({ type: 'view', view }); } return; }
    // A hidden tab keeps no page: it is made again when shown, and keeps its own picks (historyview.js).
    this.panel = vscode.window.createWebviewPanel('faustianHistory', i18n.t('hTitle'), vscode.ViewColumn.Active, { enableScripts: true, localResourceRoots: [vscode.Uri.joinPath(this.root, 'media')] });
    this.asked = true;
    this.panel.iconPath = new vscode.ThemeIcon('history');
    this.panel.webview.onDidReceiveMessage((m) => {
      // The part asked for goes with the first page; a page made again keeps the part it showed.
      if (m.type === 'ready') { this.ready = true; this.refresh(this.asked ? this.view : undefined); this.asked = false; }
      else if (m.type === 'firsts') { this.panel.webview.postMessage({ type: 'firsts', firsts: this.getFirsts(m.chats || []) }); }
      else { this.onAction(m); }
    });
    this.panel.onDidChangeViewState(() => { if (this.panel && !this.panel.visible) { this.ready = false; } });
    this.panel.onDidDispose(() => { this.panel = null; this.ready = false; });
    this.panel.webview.html = this.html(this.panel.webview);
  }

  /**
   * Redraws the tab with the current list and statistics, when it is open.
   * @param {string} [view] The part to switch to; the page keeps its own choice when left out.
   */
  refresh(view) {
    if (this.panel && this.ready) { this.panel.webview.postMessage({ type: 'state', ...this.getState(), ...(view ? { view } : {}) }); }
  }

  html(webview) {
    const asset = (file) => webview.asWebviewUri(vscode.Uri.joinPath(this.root, 'media', file));
    const nonce = Math.random().toString(36).slice(2) + Date.now().toString(36);
    const strings = JSON.stringify({ lang: i18n.language(), ...i18n.all() }).replace(/</g, '\\u003c');
    return `<!DOCTYPE html>
<html lang="${i18n.language()}">
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src ${webview.cspSource}; style-src ${webview.cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}';">
  <link rel="stylesheet" href="${asset('history.css')}">
</head>
<body>
  <div id="root"></div>
  <script nonce="${nonce}">window.STR = ${strings};</script>
  <script nonce="${nonce}" src="${asset('historyview.js')}"></script>
</body>
</html>`;
  }
}

module.exports = { HistoryPanel };
