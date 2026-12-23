// The Faustian shell (docs/plans/redesign/shell-architecture.md): one webview tab beside the editor's
// own workbench. The top bar is drawn by the frame in the workbench page (build/frame/); this page
// tells it what to show and gets back the area the user picked.
// Step 1 of the migration (§7): the shell draws Pano. Ajanlar, Projeler and İşler open today's views
// (the Chats view and chat tabs, the Projects container, the Jobs view), Kod is the plain workbench.
const vscode = require('vscode');
const fs = require('fs');
const path = require('path');

const AREAS = ['pano', 'ajanlar', 'projeler', 'isler', 'kod'];
/** The areas this page always draws; areas registered with registerArea are drawn too, the others are the editor's own views. */
const DRAWN = ['pano'];
/** Areas that may be registered (Kod is the editor's workbench). */
const REGISTRABLE = ['ajanlar', 'projeler', 'isler'];
const VIEW_TYPE = 'faustian.shell';
const CHAT_VIEW_TYPE = 'faustianChat';
const TITLE = 'Faustian';

class Shell {
  /**
   * @param {vscode.ExtensionContext} context
   * @param {{ summary: () => object, log: (what: string, data?: object) => void, newChat: () => void, decide: (chat: string, item: string, kind: string) => void, openChat: (chat: string) => void, strings: () => object }} deps
   */
  constructor(context, deps) {
    this.context = context;
    this.deps = deps;
    /** @type {vscode.WebviewPanel|null} */
    this.panel = null;
    this.area = 'pano';
    /** The shell area shown last, to come back to from the editor's views. */
    this.lastShellArea = 'pano';
    this.switching = false;
    /** More than 0 while chats are brought back at start: the tabs they open do not move the area. */
    this.quiet = 0;
    /** area -> { data(): object, onMessage?(msg): void }, see registerArea. */
    this.areas = new Map();
    /** page -> { label, area?, data(): object, onMessage?(msg): void }, see registerPage. */
    this.pages = new Map();
    /** The page shown over the area (notes, first start), or null. */
    this.page = null;
  }

  /**
   * A page drawn over the shell's areas (notes, first start): its page code is
   * media/shell/pages/<name>.js (and .css), which calls FaustianShell.registerPage(name, draw). It
   * shows until the user picks an area; `area` is the area its tab stands under when that one is
   * drawn. `label` names it in ⌘K. Call before the panel is created.
   */
  registerPage(name, provider) {
    if (!/^[a-z][a-z-]{1,19}$/.test(name) || this.pages.has(name) || !provider || typeof provider.data !== 'function') { return false; }
    this.pages.set(name, provider);
    if (this.panel) { this.panel.webview.html = this.html(this.panel.webview); }
    return true;
  }

  /** Shows a registered page over the shell. */
  async openPage(name) {
    const provider = this.pages.get(name);
    if (!provider) { return false; }
    const under = provider.area && this.drawn().includes(provider.area) ? provider.area : this.drawn().includes(this.area) ? this.area : this.lastShellArea;
    await this.setArea(under);
    this.page = name;
    this.refresh();
    return true;
  }

  /**
   * An area drawn by the page: its page code is media/shell/areas/<area>.js (and .css when there is
   * one), which calls FaustianShell.register(area, draw). `data()` is sent with the state while the
   * area is shown; the page's FaustianShell.post(area, msg) arrives at `onMessage(msg)`.
   * Call before the panel is created (activate); call refresh() when the area's data changed.
   */
  registerArea(area, provider) {
    if (!REGISTRABLE.includes(area) || this.areas.has(area) || !provider || typeof provider.data !== 'function') { return false; }
    this.areas.set(area, provider);
    if (this.panel) { this.panel.webview.html = this.html(this.panel.webview); }
    return true;
  }

  /** The areas the page draws now. */
  drawn() { return [...DRAWN, ...this.areas.keys()]; }

  activate() {
    const { context } = this;
    context.subscriptions.push(
      vscode.commands.registerCommand('faustian.shell.open', () => this.open()),
      vscode.commands.registerCommand('faustian.shell.area', (area) => this.setArea(area)),
      vscode.commands.registerCommand('faustian.shell.commandBar', () => this.commandBar()),
      vscode.commands.registerCommand('faustian.shell.page', (name) => this.openPage(name)),
      vscode.window.registerWebviewPanelSerializer(VIEW_TYPE, { deserializeWebviewPanel: async (panel) => { if (this.enabled()) { this.attach(panel); } else { panel.dispose(); } } }),
      vscode.window.tabGroups.onDidChangeTabs(() => this.followTabs()),
    );
    vscode.commands.executeCommand('setContext', 'faustian.area', this.area);
    if (this.enabled()) { this.start(); }
    // With the setting off, a shell tab left from a time it was on is closed: Faustian looks as it did.
    else { const left = this.allTabs().filter((t) => this.isShell(t)); if (left.length) { vscode.window.tabGroups.close(left); } }
  }

  /**
   * At start the window opens on Pano. The editor brings a webview tab back to life only when it is
   * shown: a shell tab left behind a file tab would never load, and the top bar would get no hello.
   * Such a tab is closed and a new shell opened; a shell tab in front is brought back by the serializer.
   */
  async start() {
    const left = this.allTabs().filter((t) => this.isShell(t));
    if (left.some((t) => t.isActive && t.group.isActive)) { this.pendingStart = true; return; }
    if (left.length) { await vscode.window.tabGroups.close(left); }
    if (!this.panel) { this.open(); }
    this.setArea('pano');
  }

  enabled() { return !!vscode.workspace.getConfiguration('faustian.shell').get('enabled'); }

  open() {
    if (this.panel) { this.panel.reveal(this.panel.viewColumn, false); return; }
    const panel = vscode.window.createWebviewPanel(VIEW_TYPE, TITLE, { viewColumn: vscode.ViewColumn.One, preserveFocus: false }, { enableScripts: true, retainContextWhenHidden: true });
    this.attach(panel);
    // The shell's tab stays first in its group (plan A).
    vscode.commands.executeCommand('workbench.action.pinEditor');
  }

  /** @param {vscode.WebviewPanel} panel */
  attach(panel) {
    // One shell per window: a second one (restored twice) is closed.
    if (this.panel && this.panel !== panel) { panel.dispose(); return; }
    this.panel = panel;
    panel.iconPath = vscode.Uri.joinPath(this.context.extensionUri, 'media', 'activity.svg');
    const media = vscode.Uri.joinPath(this.context.extensionUri, 'media');
    panel.webview.options = { enableScripts: true, localResourceRoots: ['shell', 'shared', 'tools'].map((d) => vscode.Uri.joinPath(media, d)) };
    panel.webview.html = this.html(panel.webview);
    vscode.commands.executeCommand('setContext', 'faustian.shellOn', true);
    panel.webview.onDidReceiveMessage((m) => this.onMessage(m));
    if (this.pendingStart) { this.pendingStart = false; this.setArea('pano'); }
    panel.onDidChangeViewState(() => {
      // The shell's tab came to the front while the editor's views were shown: back to the shell.
      if (panel.active && !this.drawn().includes(this.area) && !this.switching) { this.setArea(this.lastShellArea); }
    });
    panel.onDidDispose(() => {
      this.panel = null;
      vscode.commands.executeCommand('setContext', 'faustian.shellOn', false);
      this.area = 'kod';
      vscode.commands.executeCommand('setContext', 'faustian.area', 'kod');
    });
  }

  onMessage(m) {
    if (!m || typeof m !== 'object') { return; }
    if (m.type === 'ready') { this.refresh(); return; }
    if (m.type === 'area' && AREAS.includes(m.area)) {
      const t = Number(m.t) || 0;
      if (t) { this.deps.log('shell area click', { area: m.area, ms: Date.now() - t }); }
      this.setArea(m.area);
      return;
    }
    if (m.type === 'commandBar') { this.commandBar(); return; }
    if (m.type === 'pageMsg' && typeof m.page === 'string' && this.pages.has(m.page)) {
      const provider = this.pages.get(m.page);
      Promise.resolve().then(() => provider.onMessage && provider.onMessage(m.msg)).catch((err) => this.deps.log('shell page message failed', { page: m.page, error: String(err && err.message || err) }));
      return;
    }
    if (m.type === 'closePage') { this.page = null; this.refresh(); return; }
    if (m.type === 'openPage' && typeof m.page === 'string' && this.pages.has(m.page)) { this.openPage(m.page); return; }
    if (m.type === 'areaMsg' && this.areas.has(m.area)) {
      const provider = this.areas.get(m.area);
      try { if (provider.onMessage) { provider.onMessage(m.msg); } } catch (err) { this.deps.log('shell area message failed', { area: m.area, error: String(err && err.message || err) }); }
      return;
    }
    // The bar's buttons open today's views until the shell has its own (shell-architecture.md §7).
    const PARTS = { accounts: ['faustian.accounts.focus'], computers: ['faustian.machines.openPage'], phone: ['faustian.remote.pair'], bell: ['notifications.toggleList'], settings: ['workbench.action.openSettings', '@ext:faustian.faustian'] };
    if (m.type === 'openPart' && PARTS[m.what]) { const [cmd, ...args] = PARTS[m.what]; vscode.commands.executeCommand(cmd, ...args); return; }
    if (m.type === 'newChat') { this.deps.newChat(); return; }
    if (m.type === 'decide' && typeof m.chat === 'string' && typeof m.item === 'string') { this.deps.decide(m.chat, m.item, ['allow_once', 'allow_always', 'reject_once'].includes(m.kind) ? m.kind : 'allow_once'); return; }
    if (m.type === 'openChat' && typeof m.chat === 'string') { this.deps.openChat(m.chat); return; }
    if (m.type === 'timing') { this.deps.log('shell timing', { mounted: Number(m.mounted) || 0, painted: Number(m.painted) || 0 }); }
  }

  /** Shows an area: the shell's page for the areas it draws, the editor's own views for the rest. */
  async setArea(area) {
    if (!AREAS.includes(area)) { return; }
    if (!this.panel) { this.open(); }
    this.switching = true;
    // Picking an area leaves the page shown over it.
    this.page = null;
    try {
      this.area = area;
      await vscode.commands.executeCommand('setContext', 'faustian.area', area);
      this.refresh();
      if (this.drawn().includes(area)) {
        this.lastShellArea = area;
        await Promise.all(['workbench.action.closeSidebar', 'workbench.action.closePanel', 'workbench.action.closeAuxiliaryBar'].map((c) => vscode.commands.executeCommand(c)));
        this.panel.reveal(this.panel.viewColumn, false);
        return;
      }
      if (area === 'ajanlar') {
        // Today's Ajanlar: the Chats view, and the chat tab used last.
        const tab = this.lastTab((t) => this.isChat(t));
        if (tab) { await this.showTab(tab); }
        await vscode.commands.executeCommand('faustian.chats.focus');
        return;
      }
      if (area === 'projeler') { await vscode.commands.executeCommand('workbench.view.extension.faustian-projects'); return; }
      if (area === 'isler') { await vscode.commands.executeCommand('faustian.jobs.focus'); return; }
      const tab = this.lastTab((t) => !this.isChat(t));
      if (tab) { await this.showTab(tab); }
      await vscode.commands.executeCommand('workbench.view.explorer');
    } finally {
      setTimeout(() => { this.switching = false; }, 200);
    }
  }

  async showTab(tab) {
    if (tab.input instanceof vscode.TabInputText) {
      await vscode.window.showTextDocument(tab.input.uri, { viewColumn: tab.group.viewColumn, preserveFocus: false });
    } else {
      await vscode.commands.executeCommand('workbench.action.openEditorAtIndex', tab.group.tabs.indexOf(tab));
    }
  }

  /**
   * Runs `fn` (the chats of last time brought back at start) without the tabs it opens taking the
   * window away from the area shown: afterwards the shell is in front again if one of its areas was.
   * The editor reports the new tabs a moment later, so the quiet ends a moment after `fn`.
   */
  quietly(fn) {
    this.quiet++;
    const done = () => setTimeout(() => {
      this.quiet--;
      if (!this.quiet && this.panel && this.drawn().includes(this.area)) { this.panel.reveal(this.panel.viewColumn, false); }
    }, 300);
    let out;
    try { out = fn(); } catch (err) { done(); throw err; }
    Promise.resolve(out).finally(done);
    return out;
  }

  /**
   * A tab other than the shell's came to the front: a chat tab is Ajanlar, another tab is Kod. In
   * Projeler and İşler a file opened from their views keeps the area.
   */
  followTabs() {
    if (!this.panel || this.switching || this.quiet) { return; }
    const active = vscode.window.tabGroups.activeTabGroup.activeTab;
    if (!active || this.isShell(active)) { return; }
    const next = this.isChat(active) ? 'ajanlar' : ['projeler', 'isler', 'kod'].includes(this.area) ? this.area : 'kod';
    if (next !== this.area) { this.area = next; vscode.commands.executeCommand('setContext', 'faustian.area', next); this.refresh(); }
  }

  isShell(tab) { return tab.input instanceof vscode.TabInputWebview && tab.input.viewType.endsWith(VIEW_TYPE); }
  isChat(tab) { return tab.input instanceof vscode.TabInputWebview && tab.input.viewType.endsWith(CHAT_VIEW_TYPE); }
  allTabs() { return vscode.window.tabGroups.all.flatMap((g) => g.tabs); }

  /** The tab to come back to: the active one of the active group if it fits, else the first that fits. */
  lastTab(fits) {
    const groups = [vscode.window.tabGroups.activeTabGroup, ...vscode.window.tabGroups.all];
    for (const g of groups) {
      const t = g.activeTab && !this.isShell(g.activeTab) && fits(g.activeTab) ? g.activeTab : g.tabs.find((x) => !this.isShell(x) && fits(x));
      if (t) { return t; }
    }
    return null;
  }

  async commandBar() {
    this.deps.log('shell command bar', { area: this.area });
    const pages = [...this.pages.entries()].filter(([, p]) => p.label).map(([page, p]) => ({ label: p.label, page }));
    const pick = await vscode.window.showQuickPick([...['Pano', 'Ajanlar', 'Projeler', 'İşler', 'Kod'].map((label, i) => ({ label, area: AREAS[i] })), ...pages], { placeHolder: 'Faustian ⌘K: bir alan seç' });
    if (pick && pick.page) { this.openPage(pick.page); } else if (pick) { this.setArea(pick.area); }
  }

  refresh() {
    if (!this.panel) { return; }
    const logoBase = `${this.panel.webview.asWebviewUri(vscode.Uri.joinPath(this.context.extensionUri, 'media', 'tools'))}/`;
    let areaData = null;
    const provider = this.areas.get(this.area);
    if (provider) { try { areaData = provider.data(); } catch (err) { this.deps.log('shell area data failed', { area: this.area, error: String(err && err.message || err) }); } }
    let pageData = null;
    const page = this.page && this.pages.get(this.page);
    if (page) { try { pageData = page.data(); } catch (err) { this.deps.log('shell page data failed', { page: this.page, error: String(err && err.message || err) }); } }
    this.panel.webview.postMessage({ type: 'state', area: this.area, drawn: this.drawn(), logoBase, areaData, page: page ? this.page : null, pageData, ...this.deps.summary() });
  }

  html(webview) {
    const root = vscode.Uri.joinPath(this.context.extensionUri, 'media', 'shell');
    const shared = vscode.Uri.joinPath(this.context.extensionUri, 'media', 'shared');
    const asset = (base, f) => webview.asWebviewUri(vscode.Uri.joinPath(base, f));
    const has = (f) => fs.existsSync(path.join(root.fsPath, f));
    const areas = [...this.areas.keys()];
    const pages = [...this.pages.keys()];
    const nonce = Math.random().toString(36).slice(2) + Date.now().toString(36);
    return `<!DOCTYPE html>
<html lang="tr">
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src ${webview.cspSource} data:; style-src ${webview.cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}' ${webview.cspSource};">
  <link rel="stylesheet" href="${asset(shared, 'tokens.css')}">
  <link rel="stylesheet" href="${asset(root, 'shell.css')}">
  <link rel="stylesheet" href="${asset(root, 'states.css')}">
${areas.filter((a) => has(`areas/${a}.css`)).map((a) => `  <link rel="stylesheet" href="${asset(root, `areas/${a}.css`)}">`).join('\n')}
${pages.filter((p) => has(`pages/${p}.css`)).map((p) => `  <link rel="stylesheet" href="${asset(root, `pages/${p}.css`)}">`).join('\n')}
</head>
<body>
  <main id="root" aria-live="polite"></main>
  <script nonce="${nonce}" src="${asset(root, 'states.js')}"></script>
  <script nonce="${nonce}" src="${asset(root, 'shell.js')}"></script>
${areas.filter((a) => has(`areas/${a}.js`)).map((a) => `  <script nonce="${nonce}" src="${asset(root, `areas/${a}.js`)}"></script>`).join('\n')}
${pages.filter((p) => has(`pages/${p}.js`)).map((p) => `  <script nonce="${nonce}" src="${asset(root, `pages/${p}.js`)}"></script>`).join('\n')}
</body>
</html>`;
  }
}

module.exports = { Shell, AREAS, DRAWN, REGISTRABLE };
