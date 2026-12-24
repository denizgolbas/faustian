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
/** What the top bar's buttons and ⌘K open over the areas (registerPanel); none is an area of its own. */
const PANELS = ['command', 'bell', 'accounts', 'computers', 'pair', 'settings'];
/** The bar's buttons (the frame's `open` intents) and the panel each opens. */
const PART_PANEL = { accounts: 'accounts', computers: 'computers', phone: 'pair', bell: 'bell', settings: 'settings' };
/**
 * Commands that bring up a part of the editor the drawn areas cover: a view (`….focus`,
 * `workbench.view.…`), the bottom panel or the terminal. Run while a drawn area is shown, they would
 * open it hidden under the shell; the window goes to Kod first (see uncover).
 */
const REVEALS = [
  /\.focus$/,
  /^workbench\.view\./,
  /^workbench\.panel\./,
  /^workbench\.action\.(focusPanel|togglePanel|focusSideBar|toggleSidebarVisibility|focusAuxiliaryBar|toggleAuxiliaryBar|output\.toggleOutput)$/,
  /^workbench\.action\.terminal\.(focus|new|newWithCwd|toggleTerminal|showTabs|split|focusNext|focusPrevious)$/,
  /^workbench\.actions\.view\.problems$/,
  /^workbench\.debug\.action\.toggleRepl$/,
];
const reveals = (id) => typeof id === 'string' && REVEALS.some((re) => re.test(id));
const VIEW_TYPE = 'faustian.shell';
const CHAT_VIEW_TYPE = 'faustianChat';
const TITLE = 'Faustian';

class Shell {
  /**
   * @param {vscode.ExtensionContext} context
   * @param {{ summary: () => object, log: (what: string, data?: object) => void, newChat: () => void, decide: (chat: string, item: string, kind: string) => void, openChat: (chat: string) => void, strings: () => object, fix?: (m: object) => any }} deps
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
    /** name -> { data(arg): object, onMessage?(msg, arg): void, badge?(): number, opened?(arg), closed?() }, see registerPanel. */
    this.panels = new Map();
    /** The panel open over the area (one at a time), what it was opened with, and the area to go back to when it closes. */
    this.layer = null;
    this.layerArg = null;
    this.layerFrom = null;
    /** page -> { label, area?, data(): object, onMessage?(msg): void }, see registerPage. */
    this.pages = new Map();
    /** The page shown over the area (notes, first start), or null. */
    this.page = null;
    /** Set by shell/kod.js: shows Kod's own parts when Kod is picked. */
    this.onKod = null;
  }

  /**
   * A panel opened from the top bar or ⌘K (accounts, computers, pairing, notifications, settings, the
   * command bar): its page code is media/shell/panels/<name>.js (and .css), which calls
   * FaustianShell.registerPanel(name, ...). It is drawn over the area shown; while it is open its
   * `data(arg)` is sent with the state, and FaustianShell.postPanel(name, msg) arrives at `onMessage`.
   */
  registerPanel(name, provider) {
    if (!PANELS.includes(name) || this.panels.has(name) || !provider || typeof provider.data !== 'function') { return false; }
    this.panels.set(name, provider);
    if (this.panel) { this.panel.webview.html = this.html(this.panel.webview); }
    return true;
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

  /**
   * Opens a panel over the area. From Kod (or another view of the editor's) the shell comes to the
   * front with the area it showed last, and goes back to that view when the panel closes.
   */
  async openLayer(name, arg) {
    const provider = this.panels.get(name);
    if (!provider) { return false; }
    if (!this.panel) { this.open(); }
    if (this.layer && this.layer !== name) { this.dropLayer(true); }
    this.layer = name;
    this.layerArg = arg === undefined ? null : arg;
    if (!this.drawn().includes(this.area)) {
      if (!this.layerFrom) { this.layerFrom = this.area; }
      await this.setArea(this.lastShellArea, true);
    } else {
      this.panel.reveal(this.panel.viewColumn, false);
      this.refresh();
    }
    try { if (provider.opened) { provider.opened(this.layerArg); } } catch (err) { this.deps.log('shell panel open failed', { panel: name, error: String(err && err.message || err) }); }
    return true;
  }

  /** Forgets the open panel (its provider is told); `keepFrom` keeps the view to go back to. */
  dropLayer(keepFrom) {
    if (!this.layer) { return; }
    const provider = this.panels.get(this.layer);
    this.layer = null;
    this.layerArg = null;
    if (!keepFrom) { this.layerFrom = null; }
    try { if (provider && provider.closed) { provider.closed(); } } catch { /* the provider's own problem */ }
  }

  /** Closes the open panel; back to the editor's view it was opened from, if any. */
  closeLayer() {
    if (!this.layer) { return; }
    const from = this.layerFrom;
    this.dropLayer();
    if (from && from !== this.area) { this.setArea(from); } else { this.refresh(); }
  }

  /** A message to the open panel's page code (FaustianShell.registerPanel's onMessage), apart from the state. */
  postPanel(name, msg) {
    if (!this.panel || this.layer !== name) { return false; }
    this.panel.webview.postMessage({ type: 'panelMsg', panel: name, msg });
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
      vscode.commands.registerCommand('faustian.shell.commandBar', (mode) => this.commandBar(mode === 'commands' ? 'commands' : undefined)),
      vscode.commands.registerCommand('faustian.shell.page', (name) => this.openPage(name)),
      vscode.window.registerWebviewPanelSerializer(VIEW_TYPE, { deserializeWebviewPanel: async (panel) => { if (this.enabled()) { this.attach(panel); } else { panel.dispose(); } } }),
      vscode.window.tabGroups.onDidChangeTabs(() => this.followTabs()),
    );
    const unwrap = this.watchReveals();
    if (unwrap) { context.subscriptions.push({ dispose: unwrap }); } else { this.deps.log('shell: views and terminals are not watched'); }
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

  /** True while a drawn area is shown: the editor's views, panel and terminal are covered then. */
  covering() { return !!this.panel && !this.switching && this.drawn().includes(this.area); }

  /**
   * The editor is about to show a view, the panel or a terminal that the drawn areas cover (a command
   * of ⌘K, a sign-in terminal, Docker, a tree view's focus…): the window goes to Kod, where they show.
   */
  async uncover() {
    if (!this.covering()) { return; }
    this.deps.log('shell: a hidden part was shown, to Kod', { from: this.area });
    await this.setArea('kod');
  }

  /**
   * One place for every way Faustian shows a part of the editor: its commands that reveal a view, the
   * panel or the terminal, and its terminals' show(), go through uncover first. The shell's own
   * switching (setArea, Kod's parts) is left alone. Returns the undo, or null when the API cannot be wrapped.
   */
  watchReveals() {
    const cmds = vscode.commands;
    const win = vscode.window;
    const run = cmds && cmds.executeCommand;
    const create = win && win.createTerminal;
    if (typeof run !== 'function' || typeof create !== 'function') { return null; }
    const shell = this;
    try {
      cmds.executeCommand = function (id, ...args) {
        if (reveals(id) && shell.covering()) { return shell.uncover().then(() => run.call(cmds, id, ...args)); }
        return run.call(cmds, id, ...args);
      };
      win.createTerminal = function (...args) {
        const term = create.apply(win, args);
        const show = term && term.show;
        if (typeof show === 'function') {
          try {
            term.show = function (preserveFocus) {
              if (!shell.covering()) { return show.call(term, preserveFocus); }
              shell.uncover().then(() => show.call(term, preserveFocus), () => show.call(term, preserveFocus));
              return undefined;
            };
          } catch { /* a terminal that cannot be changed is shown as it is */ }
        }
        return term;
      };
      if (cmds.executeCommand === run || win.createTerminal === create) { return null; }
    } catch { return null; }
    return () => { try { cmds.executeCommand = run; win.createTerminal = create; } catch { /* kept */ } };
  }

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
    // The extension's media: the shell's own, and the preview's page code, which Ajanlar's right
    // column mounts (shell/preview.js; its scripts sit at the top of media, and a root must be a folder).
    panel.webview.options = { enableScripts: true, localResourceRoots: [media] };
    panel.webview.html = this.html(panel.webview);
    vscode.commands.executeCommand('setContext', 'faustian.shellOn', true);
    panel.webview.onDidReceiveMessage((m) => this.onMessage(m));
    if (this.pendingStart) { this.pendingStart = false; this.setArea('pano'); }
    panel.onDidChangeViewState(() => {
      // The shell's tab came to the front while the editor's views were shown: back to the shell.
      if (panel.active && !this.drawn().includes(this.area) && !this.switching) { this.setArea(this.lastShellArea); }
      this.tellAreas('onArea', this.area);
    });
    panel.onDidDispose(() => {
      this.panel = null;
      this.dropLayer();
      this.tellAreas('onClose');
      vscode.commands.executeCommand('setContext', 'faustian.shellOn', false);
      this.area = 'kod';
      vscode.commands.executeCommand('setContext', 'faustian.area', 'kod');
    });
  }

  onMessage(m) {
    if (!m || typeof m !== 'object') { return; }
    if (m.type === 'ready') { this.tellAreas('onReady'); this.refresh(); return; }
    if (m.type === 'area' && AREAS.includes(m.area)) {
      const t = Number(m.t) || 0;
      if (t) { this.deps.log('shell area click', { area: m.area, ms: Date.now() - t }); }
      // Picking an area closes what was open over the last one.
      this.dropLayer();
      this.setArea(m.area);
      return;
    }
    if (m.type === 'commandBar') { this.commandBar(m.mode === 'commands' ? 'commands' : undefined); return; }
    // A toast the frame hid in a drawn area (shell/notices.js checks it).
    if (m.type === 'toast') { if (this.onToast) { try { this.onToast(m); } catch { /* the bell's own problem */ } } return; }
    if (m.type === 'panelMsg' && typeof m.panel === 'string' && this.panels.has(m.panel) && this.layer === m.panel) {
      const provider = this.panels.get(m.panel);
      try { if (provider.onMessage) { provider.onMessage(m.msg, this.layerArg); } } catch (err) { this.deps.log('shell panel message failed', { panel: m.panel, error: String(err && err.message || err) }); }
      return;
    }
    if (m.type === 'openPanel' && typeof m.panel === 'string' && this.panels.has(m.panel)) { this.openLayer(m.panel, typeof m.arg === 'string' ? m.arg.slice(0, 200) : undefined); return; }
    if (m.type === 'closePanel') { this.closeLayer(); return; }
    // The bar's buttons open the shell's own panels; pressed again, they close them.
    if (m.type === 'openPart' && Object.prototype.hasOwnProperty.call(PART_PANEL, m.what) && this.panels.has(PART_PANEL[m.what])) {
      if (this.layer === PART_PANEL[m.what]) { this.closeLayer(); } else { this.openLayer(PART_PANEL[m.what]); }
      return;
    }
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
    if (m.type === 'openPart' && Object.prototype.hasOwnProperty.call(PARTS, m.what)) { const [cmd, ...args] = PARTS[m.what]; vscode.commands.executeCommand(cmd, ...args); return; }
    if (m.type === 'newChat') { this.deps.newChat(); return; }
    if (m.type === 'decide' && typeof m.chat === 'string' && typeof m.item === 'string') { this.deps.decide(m.chat, m.item, ['allow_once', 'allow_always', 'reject_once'].includes(m.kind) ? m.kind : 'allow_once'); return; }
    if (m.type === 'openChat' && typeof m.chat === 'string') { this.deps.openChat(m.chat); return; }
    // A state's one-click way on (shell/fixes.js checks what it names).
    if (m.type === 'fix' && m.fix && typeof m.fix === 'object' && this.deps.fix) { Promise.resolve(this.deps.fix(m.fix)).catch((err) => this.deps.log('shell fix failed', { error: String(err && err.message || err) })); return; }
    // The answer to an agent's question on a work item (Pano's SORU card).
    if (m.type === 'answer' && typeof m.project === 'string' && typeof m.item === 'string' && typeof m.text === 'string' && m.text.trim() && m.text.length <= 4000 && this.deps.answer) { this.deps.answer(m.project, m.item, m.text.trim()); return; }
    if (m.type === 'timing') { this.deps.log('shell timing', { mounted: Number(m.mounted) || 0, painted: Number(m.painted) || 0 }); }
  }

  /** Shows an area: the shell's page for the areas it draws, the editor's own views for the rest. */
  async setArea(area, keepLayer) {
    if (!AREAS.includes(area)) { return; }
    // An area of the editor's own views cannot have the shell's panels over it.
    if (!keepLayer && this.layer && !this.drawn().includes(area)) { this.dropLayer(); }
    if (!this.panel) { this.open(); }
    this.switching = true;
    // Picking an area leaves the page shown over it.
    this.page = null;
    try {
      this.area = area;
      this.tellAreas('onArea', area);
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
      // Kod's own parts (shell/kod.js): its files, its agent dock and its bottom panel.
      if (this.onKod) { await this.onKod(); } else { await vscode.commands.executeCommand('workbench.view.explorer'); }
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
    if (next !== this.area) {
      this.area = next; this.dropLayer(); this.tellAreas('onArea', next); vscode.commands.executeCommand('setContext', 'faustian.area', next); this.refresh();
      if (next === 'kod' && this.onKod) { Promise.resolve(this.onKod()).catch(() => {}); }
    }
  }

  /** Calls an optional hook of every registered area (onArea when the area shown changed, onReady when the page loaded, onClose when the shell's tab closed). */
  tellAreas(hook, ...args) {
    for (const [area, provider] of this.areas) {
      if (typeof provider[hook] !== 'function') { continue; }
      try { provider[hook](...args); } catch (err) { this.deps.log('shell area hook failed', { area, hook, error: String(err && err.message || err) }); }
    }
  }

  /** A message to an area's page code (FaustianShell.listen); only for a registered area. */
  postArea(area, msg) {
    if (this.panel && this.areas.has(area)) { this.panel.webview.postMessage({ type: 'areaMsg', area, msg }); }
  }

  /** True while the shell's tab is shown in its group. */
  shown() { return !!this.panel && this.panel.visible !== false; }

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

  /**
   * ⌘K, and ⌘⇧P or F1 (`mode` 'commands': the bar opens on its commands, as the editor's palette
   * would) outside Kod's editor and terminal; there the editor keeps its own palette.
   */
  async commandBar(mode) {
    this.deps.log('shell command bar', { area: this.area, ...(mode ? { mode } : {}) });
    // The drawn command bar (14-komut) when it is there; ⌘K again closes it.
    if (this.panels.has('command')) { if (this.layer === 'command') { this.closeLayer(); } else { await this.openLayer('command', mode); } return; }
    if (mode === 'commands') { await vscode.commands.executeCommand('workbench.action.showCommands'); return; }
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
    let panelData = null;
    const layer = this.layer && this.panels.get(this.layer);
    if (layer) { try { panelData = layer.data(this.layerArg); } catch (err) { this.deps.log('shell panel data failed', { panel: this.layer, error: String(err && err.message || err) }); } }
    const panelBadges = {};
    for (const [name, p] of this.panels) { if (p.badge) { try { panelBadges[name] = Math.max(0, Math.min(999, Math.round(Number(p.badge()) || 0))); } catch { /* none */ } } }
    let pageData = null;
    const page = this.page && this.pages.get(this.page);
    if (page) { try { pageData = page.data(); } catch (err) { this.deps.log('shell page data failed', { page: this.page, error: String(err && err.message || err) }); } }
    this.panel.webview.postMessage({ type: 'state', area: this.area, drawn: this.drawn(), logoBase, areaData, panel: layer ? this.layer : null, panelData, panelBadges, page: page ? this.page : null, pageData, ...this.deps.summary() });
  }

  html(webview) {
    const root = vscode.Uri.joinPath(this.context.extensionUri, 'media', 'shell');
    const shared = vscode.Uri.joinPath(this.context.extensionUri, 'media', 'shared');
    const asset = (base, f) => webview.asWebviewUri(vscode.Uri.joinPath(base, f));
    const has = (f) => fs.existsSync(path.join(root.fsPath, f));
    const areas = [...this.areas.keys()];
    const panels = [...this.panels.keys()];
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
${panels.filter((p) => has(`panels/${p}.css`)).map((p) => `  <link rel="stylesheet" href="${asset(root, `panels/${p}.css`)}">`).join('\n')}
${pages.filter((p) => has(`pages/${p}.css`)).map((p) => `  <link rel="stylesheet" href="${asset(root, `pages/${p}.css`)}">`).join('\n')}
</head>
<body>
  <main id="root" aria-live="polite"></main>
  <script nonce="${nonce}" src="${asset(root, 'states.js')}"></script>
  <script nonce="${nonce}" src="${asset(root, 'shell.js')}"></script>
  <script nonce="${nonce}" src="${asset(root, 'clip.js')}"></script>
  <script nonce="${nonce}" src="${asset(root, 'chat-order.js')}"></script>
${areas.filter((a) => has(`areas/${a}.js`)).map((a) => `  <script nonce="${nonce}" src="${asset(root, `areas/${a}.js`)}"></script>`).join('\n')}
${panels.filter((p) => has(`panels/${p}.js`)).map((p) => `  <script nonce="${nonce}" src="${asset(root, `panels/${p}.js`)}"></script>`).join('\n')}
${pages.filter((p) => has(`pages/${p}.js`)).map((p) => `  <script nonce="${nonce}" src="${asset(root, `pages/${p}.js`)}"></script>`).join('\n')}
</body>
</html>`;
  }
}

module.exports = { Shell, AREAS, DRAWN, REGISTRABLE, PANELS, PART_PANEL, reveals };
