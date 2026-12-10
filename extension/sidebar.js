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
    /** Called when the panel becomes visible (used to refresh data). @type {() => void} */
    this.onVisible = () => {};
  }

  resolveWebviewView(view) {
    this.view = view;
    view.webview.options = { enableScripts: true, localResourceRoots: [vscode.Uri.joinPath(this.root, 'media'), ...this.extraRoots()] };
    view.webview.html = this.html(view.webview);
    view.webview.onDidReceiveMessage((m) => {
      if (m.type === 'ready') { this.refresh(); this.onVisible(); } else { this.onAction(m); }
    });
    view.onDidChangeVisibility(() => { if (view.visible) { this.refresh(); this.onVisible(); } });
    view.onDidDispose(() => { this.view = null; });
  }

  /** Redraws the panel with the current state. */
  refresh() {
    if (this.view && this.view.visible) { this.view.webview.postMessage({ type: 'state', ...this.getState(this) }); }
  }

  /** Sends a message to the panel's page (an answer to something it asked for). */
  post(message) {
    if (this.view) { this.view.webview.postMessage(message); }
  }

  /** Address a local file can be loaded from inside this panel. */
  fileUri(file) {
    return this.view ? this.view.webview.asWebviewUri(vscode.Uri.file(file)).toString() : null;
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
  <link rel="stylesheet" href="${asset('side.css')}">
</head>
<body>
  <div id="root"></div>
  <script nonce="${nonce}">window.STR = ${strings}; window.KIND = ${JSON.stringify(this.kind)};</script>
  <script nonce="${nonce}" src="${asset('side.js')}"></script>
</body>
</html>`;
  }
}

module.exports = { SidePanel };
