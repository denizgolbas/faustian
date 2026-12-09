// Viewers for files the editor cannot show itself: PDFs (drawn with pdf.js) and spreadsheets
// (.xlsx, .xlsm, .csv, .tsv as a grid). Both are read-only custom editors, so these files open in
// them wherever they are opened from.
const vscode = require('vscode');
const path = require('path');
const { readTable } = require('./tables');
const i18n = require('./i18n');

const PDF_VIEW = 'faustian.pdf';
const TABLE_VIEW = 'faustian.table';
/** File extension → the viewer that shows it. */
const VIEWERS = { '.pdf': PDF_VIEW, '.xlsx': TABLE_VIEW, '.xlsm': TABLE_VIEW, '.csv': TABLE_VIEW, '.tsv': TABLE_VIEW };

const nonce = () => Math.random().toString(36).slice(2) + Date.now().toString(36);
const strings = () => JSON.stringify(i18n.all()).replace(/</g, '\\u003c');

class Viewer {
  /**
   * @param {vscode.Uri} root Extension root.
   * @param {(...parts: any[]) => void} log
   */
  constructor(root, log) {
    this.root = root;
    this.log = log;
  }

  openCustomDocument(uri) {
    return { uri, dispose() {} };
  }

  asset(webview, ...parts) {
    return webview.asWebviewUri(vscode.Uri.joinPath(this.root, 'media', ...parts)).toString();
  }
}

class PdfViewer extends Viewer {
  resolveCustomEditor(document, panel) {
    const webview = panel.webview;
    webview.options = { enableScripts: true, localResourceRoots: [vscode.Uri.joinPath(this.root, 'media'), vscode.Uri.file(path.dirname(document.uri.fsPath))] };
    const n = nonce();
    const globals = { PDFJS_URL: this.asset(webview, 'pdfjs', 'pdf.min.mjs'), PDFJS_WORKER_URL: this.asset(webview, 'pdfjs', 'pdf.worker.min.mjs'), PDF_URL: webview.asWebviewUri(document.uri).toString() };
    webview.onDidReceiveMessage((m) => this.log('pdf viewer', m.type, { file: document.uri.fsPath, pages: m.pages, error: m.error }));
    webview.html = `<!DOCTYPE html>
<html>
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; img-src ${webview.cspSource} blob: data:; font-src ${webview.cspSource} data:; connect-src ${webview.cspSource}; worker-src ${webview.cspSource} blob:; script-src 'nonce-${n}' ${webview.cspSource} blob: 'wasm-unsafe-eval';">
  <link rel="stylesheet" href="${this.asset(webview, 'viewer.css')}">
</head>
<body>
  <div id="pdfbar"><span id="info"></span><span style="flex:1"></span><button id="zout" aria-label="Zoom Out">−</button><button id="zin" aria-label="Zoom In">+</button></div>
  <div id="pages"></div>
  <script nonce="${n}">window.STR = ${strings()}; Object.assign(window, ${JSON.stringify(globals)});</script>
  <script nonce="${n}" type="module" src="${this.asset(webview, 'pdfview.js')}"></script>
</body>
</html>`;
  }
}

class TableViewer extends Viewer {
  resolveCustomEditor(document, panel) {
    const webview = panel.webview;
    webview.options = { enableScripts: true, localResourceRoots: [vscode.Uri.joinPath(this.root, 'media')] };
    const n = nonce();
    webview.onDidReceiveMessage((m) => {
      if (m.type !== 'ready') { this.log('table viewer', m.type, { file: document.uri.fsPath, sheets: m.sheets }); return; }
      try {
        webview.postMessage({ type: 'table', table: readTable(document.uri.fsPath) });
      } catch (err) {
        this.log('table viewer failed', { file: document.uri.fsPath, error: String(err && err.message || err) });
        webview.postMessage({ type: 'failed', message: `${i18n.t('tableFailed')} ${err && err.message || err}` });
      }
    });
    webview.html = `<!DOCTYPE html>
<html>
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; script-src 'nonce-${n}';">
  <link rel="stylesheet" href="${this.asset(webview, 'viewer.css')}">
</head>
<body>
  <div id="tabs"></div>
  <div id="grid"></div>
  <script nonce="${n}">window.STR = ${strings()};</script>
  <script nonce="${n}" src="${this.asset(webview, 'tableview.js')}"></script>
</body>
</html>`;
  }
}

/** Registers both viewers. */
function registerViewers(context, log) {
  const options = { webviewOptions: { retainContextWhenHidden: true }, supportsMultipleEditorsPerDocument: true };
  context.subscriptions.push(
    vscode.window.registerCustomEditorProvider(PDF_VIEW, new PdfViewer(context.extensionUri, log), options),
    vscode.window.registerCustomEditorProvider(TABLE_VIEW, new TableViewer(context.extensionUri, log), options),
  );
}

module.exports = { registerViewers, VIEWERS };
